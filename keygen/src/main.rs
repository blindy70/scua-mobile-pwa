use clap::{Parser, Subcommand};
use ed25519_dalek::{SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "keygen", about = "SCUA License Key Generator")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    #[command(about = "Generate Ed25519 key pair (run once)")]
    GenerateKeys,

    #[command(about = "Issue a new license key")]
    Issue {
        #[arg(short, long)]
        #[clap(value_enum)]
        license_type: LicenseType,

        #[arg(short, long)]
        expiry: Option<String>,
    },

    #[command(about = "Verify a license key")]
    Verify {
        key: String,
    },

    #[command(about = "List previously issued keys")]
    List,
}

#[derive(clap::ValueEnum, Clone, Copy)]
enum LicenseType {
    Perpetual,
    Subscription,
}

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

fn generate_keys() {
    let dir = keys_dir();
    if !dir.exists() {
        fs::create_dir_all(&dir).expect("Error creating keys directory");
    }

    if private_key_path().exists() {
        eprintln!("Ya existen claves en keys/. Borra la carpeta keys/ si quieres regenerar.");
        return;
    }

    let mut csprng = rand::thread_rng();
    let signing_key = SigningKey::generate(&mut csprng);
    let verifying_key: VerifyingKey = signing_key.verifying_key();

    let private_bytes = signing_key.to_bytes();
    let public_bytes = verifying_key.to_bytes();

    fs::write(private_key_path(), &private_bytes).expect("Error writing private key");
    fs::write(public_key_path(), &public_bytes).expect("Error writing public key");

    println!("Par de claves generado:");
    println!("  Privada: keys/private.key");
    println!("  Pública: keys/public.key");
    println!();
    println!("Pública (hex): {}", hex_string(&public_bytes));
    println!();
    println!("IMPORTANTE: keys/private.key NUNCA debe compartirse ni subirse al repositorio.");
}

fn hex_string(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02X}", b)).collect::<Vec<_>>().join("")
}

fn issue_key(license_type: LicenseType, expiry: Option<String>) {
    let private_path = private_key_path();
    if !private_path.exists() {
        eprintln!("No se encontraron claves. Ejecuta primero: keygen generate-keys");
        return;
    }

    let private_bytes = fs::read(&private_path).expect("Error reading private key");
    let private_array: [u8; 32] = private_bytes.try_into().expect("Private key must be 32 bytes");
    let signing_key = SigningKey::from_bytes(&private_array);

    let expiry_ts = match expiry {
        Some(date_str) => {
            let dt = chrono::NaiveDateTime::parse_from_str(&format!("{} 00:00:00", date_str), "%Y-%m-%d %H:%M:%S")
                .or_else(|_| chrono::NaiveDateTime::parse_from_str(&date_str, "%Y-%m-%dT%H:%M:%S"))
                .expect("Formato de fecha inválido. Usa: YYYY-MM-DD");
            Some(dt.and_utc().timestamp())
        }
        None => None,
    };

    let now = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S").to_string();
    let key_id = uuid::Uuid::new_v4().to_string();

    let type_str = match license_type {
        LicenseType::Perpetual => "perpetual",
        LicenseType::Subscription => "subscription",
    };

    let payload = LicensePayload {
        product: "SCUA".to_string(),
        license_type: type_str.to_string(),
        expiry: expiry_ts,
        key_id: key_id.clone(),
        created_at: now.clone(),
    };

    let payload_json = serde_json::to_vec(&payload).expect("Error serializing payload");
    let signature = signing_key.sign(&payload_json);

    let mut data = payload_json;
    data.extend_from_slice(signature.to_bytes().as_slice());

    let encoded = base32::encode(base32::Alphabet::RFC4648 { padding: true }, &data);
    let license_key = format!("SCUA-{}", encoded);

    // Save to history
    let record = KeyRecord {
        key_id,
        license_type: type_str.to_string(),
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
    fs::write(history_path(), serde_json::to_string_pretty(&records).unwrap()).expect("Error saving history");

    println!("Licencia generada:");
    println!("  Tipo: {}", type_str);
    if let Some(ts) = expiry_ts {
        let dt = chrono::DateTime::from_timestamp(ts, 0).unwrap();
        println!("  Expira: {}", dt.format("%Y-%m-%d"));
    } else {
        println!("  Expira: nunca (perpetua)");
    }
    println!("  Clave: {}", license_key);
}

fn verify_key(key: &str) {
    let public_path = public_key_path();
    if !public_path.exists() {
        eprintln!("No se encontró la clave pública. Ejecuta primero: keygen generate-keys");
        return;
    }

    let public_bytes = fs::read(&public_path).expect("Error reading public key");
    let public_array: [u8; 32] = public_bytes.try_into().expect("Public key must be 32 bytes");
    let verifying_key = VerifyingKey::from_bytes(&public_array).expect("Invalid public key");

    let stripped = key.trim().strip_prefix("SCUA-").expect("Formato inválido: debe empezar con SCUA-");

    let decoded = base32::decode(base32::Alphabet::RFC4648 { padding: true }, stripped)
        .expect("Base32 inválido");

    if decoded.len() < 64 {
        eprintln!("Clave demasiado corta");
        return;
    }

    let sig_len = 64;
    let payload_bytes = &decoded[..decoded.len() - sig_len];
    let signature_bytes = &decoded[decoded.len() - sig_len..];

    use ed25519_dalek::Verifier;
    let signature = ed25519_dalek::Signature::from_bytes(signature_bytes.try_into().unwrap());

    match verifying_key.verify(payload_bytes, &signature) {
        Ok(()) => {
            let payload: LicensePayload = serde_json::from_slice(payload_bytes).unwrap();
            println!("Firma VÁLIDA");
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
                    println!("  Días restantes: {}", days);
                }
            } else {
                println!("  Expira: nunca (perpetua)");
            }
            println!("  Key ID: {}", payload.key_id);
        }
        Err(e) => {
            eprintln!("Firma INVÁLIDA: {}", e);
        }
    }
}

fn list_keys() {
    if !history_path().exists() {
        println!("No hay claves registradas.");
        return;
    }

    let data = fs::read_to_string(history_path()).unwrap_or_default();
    let records: Vec<KeyRecord> = serde_json::from_str(&data).unwrap_or_default();

    println!("Claves generadas ({}):\n", records.len());
    for (i, r) in records.iter().enumerate() {
        println!("  {}. [{}] {} — {}", i + 1, r.license_type, &r.key[..30], r.key_id);
    }
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::GenerateKeys => generate_keys(),
        Commands::Issue { license_type, expiry } => issue_key(license_type, expiry),
        Commands::Verify { key } => verify_key(&key),
        Commands::List => list_keys(),
    }
}
