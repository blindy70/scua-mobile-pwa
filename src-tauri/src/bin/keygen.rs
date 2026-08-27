use ed25519_dalek::{SigningKey, VerifyingKey, Signer, Verifier};
use rand_core::OsRng;
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Serialize, Deserialize, Clone)]
struct LicensePayload {
    product: String,
    license_type: String,
    expiry: Option<i64>,
    key_id: String,
    created_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct KeyRecord {
    key_id: String,
    license_type: String,
    key: String,
    created_at: String,
}

fn keys_dir() -> PathBuf {
    PathBuf::from("keys")
}

fn private_key_path() -> PathBuf {
    keys_dir().join("private.key")
}

fn public_key_path() -> PathBuf {
    keys_dir().join("public.key")
}

fn history_path() -> PathBuf {
    keys_dir().join("history.json")
}

fn hex_string(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02X}", b)).collect::<Vec<_>>().join("")
}

fn cmd_generate_keys() {
    let dir = keys_dir();
    if !dir.exists() {
        fs::create_dir_all(&dir).expect("Error creando directorio keys/");
    }

    if private_key_path().exists() {
        eprintln!("Ya existen claves en keys/. Borra la carpeta keys/ si quieres regenerar.");
        return;
    }

    let signing_key = SigningKey::generate(&mut OsRng);
    let verifying_key: VerifyingKey = signing_key.verifying_key();

    let private_bytes = signing_key.to_bytes();
    let public_bytes = verifying_key.to_bytes();

    fs::write(private_key_path(), &private_bytes).expect("Error escribiendo clave privada");
    fs::write(public_key_path(), &public_bytes).expect("Error escribiendo clave pública");

    println!("Par de claves generado:");
    println!("  Privada: keys/private.key");
    println!("  Pública: keys/public.key");
    println!();
    println!("Pública (hex): {}", hex_string(&public_bytes));
    println!();
    println!("IMPORTANTE: keys/private.key NUNCA debe compartirse ni subirse al repositorio.");
}

fn cmd_issue(license_type: &str, expiry: Option<&str>) {
    let private_path = private_key_path();
    if !private_path.exists() {
        eprintln!("No se encontraron claves. Ejecuta primero: scua-keygen generate-keys");
        return;
    }

    if license_type != "perpetual" && license_type != "subscription" {
        eprintln!("Tipo de licencia inválido: {}. Usa 'perpetual' o 'subscription'.", license_type);
        return;
    }

    let private_bytes = fs::read(&private_path).expect("Error leyendo clave privada");
    let private_array: [u8; 32] = private_bytes.try_into().expect("La clave privada debe tener 32 bytes");
    let signing_key = SigningKey::from_bytes(&private_array);

    let expiry_ts = match expiry {
        Some(date_str) => {
            let dt = chrono::NaiveDateTime::parse_from_str(
                &format!("{} 00:00:00", date_str),
                "%Y-%m-%d %H:%M:%S",
            )
            .or_else(|_| chrono::NaiveDateTime::parse_from_str(date_str, "%Y-%m-%dT%H:%M:%S"))
            .expect("Formato de fecha inválido. Usa: YYYY-MM-DD");
            Some(dt.and_utc().timestamp())
        }
        None => None,
    };

    let now = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S").to_string();
    let key_id = uuid::Uuid::new_v4().to_string();

    let payload = LicensePayload {
        product: "SCUA".to_string(),
        license_type: license_type.to_string(),
        expiry: expiry_ts,
        key_id: key_id.clone(),
        created_at: now.clone(),
    };

    let payload_json = serde_json::to_vec(&payload).expect("Error serializando payload");
    let signature = signing_key.sign(&payload_json);

    let mut data = payload_json;
    data.extend_from_slice(signature.to_bytes().as_slice());

    let encoded = base32::encode(base32::Alphabet::RFC4648 { padding: true }, &data);
    let license_key = format!("SCUA-{}", encoded);

    let record = KeyRecord {
        key_id,
        license_type: license_type.to_string(),
        key: license_key.clone(),
        created_at: now,
    };

    let mut records: Vec<KeyRecord> = if history_path().exists() {
        let data = fs::read_to_string(history_path()).unwrap_or_default();
        serde_json::from_str(&data).unwrap_or_default()
    } else {
        Vec::new()
    };
    records.push(record);
    fs::write(
        history_path(),
        serde_json::to_string_pretty(&records).unwrap(),
    )
    .expect("Error guardando historial");

    println!("Licencia generada:");
    println!("  Tipo: {}", license_type);
    if let Some(ts) = expiry_ts {
        let dt = chrono::DateTime::from_timestamp(ts, 0).unwrap();
        println!("  Expira: {}", dt.format("%Y-%m-%d"));
    } else {
        println!("  Expira: nunca (perpetua)");
    }
    println!("  Clave: {}", license_key);
}

fn cmd_verify(key: &str) {
    let public_path = public_key_path();
    if !public_path.exists() {
        eprintln!("No se encontró la clave pública. Ejecuta primero: scua-keygen generate-keys");
        return;
    }

    let public_bytes = fs::read(&public_path).expect("Error leyendo clave pública");
    let public_array: [u8; 32] = public_bytes.try_into().expect("La clave pública debe tener 32 bytes");
    let verifying_key = VerifyingKey::from_bytes(&public_array).expect("Clave pública inválida");

    let stripped = key
        .trim()
        .trim_start_matches('"')
        .trim_end_matches('"')
        .strip_prefix("SCUA-")
        .expect("Formato invalido: debe empezar con SCUA-");

    let decoded = base32::decode(base32::Alphabet::RFC4648 { padding: true }, stripped)
        .expect("Base32 inválido");

    if decoded.len() < 64 {
        eprintln!("Clave demasiado corta");
        return;
    }

    let sig_len = 64;
    let payload_bytes = &decoded[..decoded.len() - sig_len];
    let signature_bytes = &decoded[decoded.len() - sig_len..];

    let signature = ed25519_dalek::Signature::from_bytes(signature_bytes.try_into().unwrap());

    match verifying_key.verify(payload_bytes, &signature) {
        Ok(()) => {
            let payload: LicensePayload = serde_json::from_slice(payload_bytes).unwrap();
            println!("Firma VALIDA");
            println!("  Producto: {}", payload.product);
            println!("  Tipo: {}", payload.license_type);
            if let Some(ts) = payload.expiry {
                let dt = chrono::DateTime::from_timestamp(ts, 0).unwrap();
                println!("  Expira: {}", dt.format("%Y-%m-%d %H:%M:%S"));
                let now = chrono::Utc::now().timestamp();
                if now > ts {
                    println!("  Estado: EXPIRADA");
                } else {
                    let days = (ts - now) / 86400;
                    println!("  Dias restantes: {}", days);
                }
            } else {
                println!("  Expira: nunca (perpetua)");
            }
            println!("  Key ID: {}", payload.key_id);
        }
        Err(e) => {
            eprintln!("Firma INVALIDA: {}", e);
        }
    }
}

fn cmd_list() {
    if !history_path().exists() {
        println!("No hay claves registradas.");
        return;
    }

    let data = fs::read_to_string(history_path()).unwrap_or_default();
    let records: Vec<KeyRecord> = serde_json::from_str(&data).unwrap_or_default();

    println!("Claves generadas ({}):\n", records.len());
    for (i, r) in records.iter().enumerate() {
        let short_key = if r.key.len() > 30 {
            &r.key[..30]
        } else {
            &r.key
        };
        println!("  {}. [{}] {}... — {}", i + 1, r.license_type, short_key, r.key_id);
    }
}

fn print_usage() {
    println!("SCUA License Key Generator\n");
    println!("Uso: scua-keygen <comando> [opciones]\n");
    println!("Comandos:");
    println!("  generate-keys              Generar par de claves Ed25519 (ejecutar una vez)");
    println!("  issue -t <tipo> [-e <fecha>] Emitir una licencia");
    println!("  verify <clave>             Verificar una licencia");
    println!("  list                       Listar claves generadas\n");
    println!("Opciones de issue:");
    println!("  -t, --type <tipo>          perpetual | subscription (obligatorio)");
    println!("  -e, --expiry <fecha>       Fecha de expiracion YYYY-MM-DD (requerido para subscription)");
}

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        print_usage();
        return;
    }

    match args[1].as_str() {
        "generate-keys" => cmd_generate_keys(),
        "issue" => {
            let mut license_type: Option<String> = None;
            let mut expiry: Option<String> = None;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "-t" | "--type" => {
                        i += 1;
                        if i < args.len() {
                            license_type = Some(args[i].clone());
                        }
                    }
                    "-e" | "--expiry" => {
                        i += 1;
                        if i < args.len() {
                            expiry = Some(args[i].clone());
                        }
                    }
                    other => {
                        // If it's not a flag, treat as type for backwards compat
                        if license_type.is_none() {
                            license_type = Some(other.to_string());
                        } else if expiry.is_none() {
                            expiry = Some(other.to_string());
                        }
                    }
                }
                i += 1;
            }
            match license_type {
                Some(t) => cmd_issue(&t, expiry.as_deref()),
                None => {
                    eprintln!("Error: Debes especificar el tipo de licencia.");
                    println!("Uso: scua-keygen issue -t perpetual");
                    println!("      scua-keygen issue -t subscription -e 2025-12-31");
                }
            }
        }
        "verify" => {
            if args.len() < 3 {
                eprintln!("Error: Debes proporcionar la clave a verificar.");
                println!("Uso: scua-keygen verify SCUA-XXXX...");
                return;
            }
            cmd_verify(&args[2]);
        }
        "list" => cmd_list(),
        "--help" | "-h" | "help" => print_usage(),
        other => {
            eprintln!("Comando desconocido: {}", other);
            println!();
            print_usage();
        }
    }
}
