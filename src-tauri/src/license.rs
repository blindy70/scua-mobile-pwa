use ed25519_dalek::{VerifyingKey, Verifier, Signature};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LicensePayload {
    pub product: String,
    pub license_type: String,
    pub expiry: Option<i64>,
    pub key_id: String,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LicenseStatus {
    pub valid: bool,
    pub license_type: Option<String>,
    pub expires_at: Option<String>,
    pub days_remaining: Option<i64>,
    pub trial_available: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LicenseBackup {
    pub license_key: String,
    pub license_type: String,
    pub expires_at: Option<String>,
    pub activated_at: String,
}

// Ed25519 public key — split into two halves XORed with different masks.
// Reconstructed at runtime to avoid a contiguous 32-byte literal in the binary.
// Key: 8A812644EAE3B7AAB551397420D4F5274B3A0FF4EE4A7BC11875D4174E06A2EA
fn get_public_key_bytes() -> [u8; 32] {
    const MASK_A: [u8; 16] = [0xF3, 0x2C, 0x8B, 0x19, 0x57, 0xA0, 0xD2, 0x6E, 0xCC, 0xB8, 0x41, 0xF0, 0x93, 0x7E, 0x18, 0x4D];
    const MASK_B: [u8; 16] = [0xA1, 0x0F, 0x65, 0xE7, 0x22, 0x4D, 0x8C, 0x34, 0x1A, 0xC1, 0xA0, 0x23, 0x5D, 0xCA, 0x9E, 0xB5];
    const ENC_A: [u8; 16] = [0x8A ^ 0xF3, 0x81 ^ 0x2C, 0x26 ^ 0x8B, 0x44 ^ 0x19, 0xEA ^ 0x57, 0xE3 ^ 0xA0, 0xB7 ^ 0xD2, 0xAA ^ 0x6E, 0xB5 ^ 0xCC, 0x51 ^ 0xB8, 0x39 ^ 0x41, 0x74 ^ 0xF0, 0x20 ^ 0x93, 0xD4 ^ 0x7E, 0xF5 ^ 0x18, 0x27 ^ 0x4D];
    const ENC_B: [u8; 16] = [0x4B ^ 0xA1, 0x3A ^ 0x0F, 0x0F ^ 0x65, 0xF4 ^ 0xE7, 0xEE ^ 0x22, 0x4A ^ 0x4D, 0x7B ^ 0x8C, 0xC1 ^ 0x34, 0x18 ^ 0x1A, 0x75 ^ 0xC1, 0xD4 ^ 0xA0, 0x17 ^ 0x23, 0x4E ^ 0x5D, 0x06 ^ 0xCA, 0xA2 ^ 0x9E, 0xEA ^ 0xB5];
    let mut key = [0u8; 32];
    for i in 0..16 {
        key[i] = ENC_A[i] ^ MASK_A[i];
        key[i + 16] = ENC_B[i] ^ MASK_B[i];
    }
    key
}

const PRODUCT_NAME: &str = "SCUA";
const BACKUP_DIR_NAME: &str = "SCUA";
const BACKUP_FILE_NAME: &str = "license_backup.json";

fn get_verifying_key() -> Result<VerifyingKey, String> {
    let key = get_public_key_bytes();
    VerifyingKey::from_bytes(&key)
        .map_err(|e| format!("Clave pública inválida: {}", e))
}

fn decode_and_verify_with_key(key_str: &str, vk: &VerifyingKey) -> Result<LicensePayload, String> {
    let stripped = key_str.trim();
    let stripped = stripped.strip_prefix("SCUA-")
        .ok_or("Formato de clave inválido: debe empezar con SCUA-")?;

    let decoded = base32::decode(base32::Alphabet::RFC4648 { padding: true }, stripped)
        .ok_or("Formato de clave inválido: base32 incorrecto")?;

    if decoded.len() < 64 {
        return Err("Formato de clave inválido: datos demasiado cortos".into());
    }

    let sig_len = 64;
    let payload_bytes = &decoded[..decoded.len() - sig_len];
    let signature_bytes = &decoded[decoded.len() - sig_len..];

    let signature = Signature::from_bytes(signature_bytes.try_into().map_err(|_| "Firma inválida")?);

    vk.verify(payload_bytes, &signature)
        .map_err(|_| "Firma inválida: la clave no fue generada con esta herramienta".to_string())?;

    let payload: LicensePayload = serde_json::from_slice(payload_bytes)
        .map_err(|e| format!("Payload inválido: {}", e))?;

    if payload.product != PRODUCT_NAME {
        return Err(format!("Licencia para producto desconocido: {}", payload.product));
    }

    Ok(payload)
}

pub fn decode_and_verify(key_str: &str) -> Result<LicensePayload, String> {
    let vk = get_verifying_key()?;
    decode_and_verify_with_key(key_str, &vk)
}

fn backup_path() -> Option<PathBuf> {
    std::env::var("PROGRAMDATA")
        .ok()
        .map(|p| PathBuf::from(p).join(BACKUP_DIR_NAME).join(BACKUP_FILE_NAME))
}

pub fn save_backup(key: &str, payload: &LicensePayload, activated_at: &str) -> Result<(), String> {
    let Some(path) = backup_path() else {
        return Ok(());
    };
    let backup = LicenseBackup {
        license_key: key.to_string(),
        license_type: payload.license_type.clone(),
        expires_at: payload.expiry.map(|_| activated_at.to_string()),
        activated_at: activated_at.to_string(),
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Error creando directorio de respaldo: {}", e))?;
    }
    let json = serde_json::to_string_pretty(&backup)
        .map_err(|e| format!("Error serializando respaldo: {}", e))?;
    std::fs::write(&path, json).map_err(|e| format!("Error escribiendo respaldo: {}", e))
}

pub fn read_backup() -> Option<LicenseBackup> {
    let path = backup_path()?;
    let data = std::fs::read_to_string(&path).ok()?;
    serde_json::from_str(&data).ok()
}

pub fn delete_backup() -> Result<(), String> {
    if let Some(path) = backup_path() {
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| format!("Error eliminando respaldo: {}", e))?;
        }
    }
    Ok(())
}

pub fn verify_and_extract(key: &str) -> Result<LicensePayload, String> {
    decode_and_verify(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{SigningKey, Signer};
    use rand_core::OsRng;

    fn hex_string(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{:02X}", b)).collect::<Vec<_>>().join("")
    }

    fn make_test_key() -> (SigningKey, VerifyingKey) {
        let signing_key = SigningKey::generate(&mut OsRng);
        let verifying_key = signing_key.verifying_key();
        (signing_key, verifying_key)
    }

    fn sign_payload(signing_key: &SigningKey, payload: &LicensePayload) -> String {
        let payload_json = serde_json::to_vec(payload).unwrap();
        let signature = signing_key.sign(&payload_json);
        let mut data = payload_json;
        data.extend_from_slice(signature.to_bytes().as_slice());
        let encoded = base32::encode(base32::Alphabet::RFC4648 { padding: true }, &data);
        format!("SCUA-{}", encoded)
    }

    fn test_payload(license_type: &str) -> LicensePayload {
        LicensePayload {
            product: "SCUA".to_string(),
            license_type: license_type.to_string(),
            expiry: None,
            key_id: uuid::Uuid::new_v4().to_string(),
            created_at: "2025-01-01T00:00:00".to_string(),
        }
    }

    #[test]
    fn test_public_key_reconstruction() {
        let key = get_public_key_bytes();
        assert_eq!(key.len(), 32);
        assert_eq!(hex_string(&key), "8A812644EAE3B7AAB551397420D4F5274B3A0FF4EE4A7BC11875D4174E06A2EA");
    }

    #[test]
    fn test_valid_key_verification() {
        let (sk, vk) = make_test_key();
        let payload = test_payload("perpetual");
        let key = sign_payload(&sk, &payload);
        let result = decode_and_verify_with_key(&key, &vk).unwrap();
        assert_eq!(result.product, "SCUA");
        assert_eq!(result.license_type, "perpetual");
        assert_eq!(result.expiry, None);
        assert_eq!(result.key_id, payload.key_id);
    }

    #[test]
    fn test_rejects_no_prefix() {
        let result = decode_and_verify("NOTSCUA-XXXX");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("SCUA-"));
    }

    #[test]
    fn test_rejects_invalid_base32() {
        let result = decode_and_verify("SCUA-INVALID!CHARS");
        assert!(result.is_err());
    }

    #[test]
    fn test_rejects_short_data() {
        let short = base32::encode(base32::Alphabet::RFC4648 { padding: true }, &[0u8; 10]);
        let result = decode_and_verify(&format!("SCUA-{}", short));
        assert!(result.is_err());
    }

    #[test]
    fn test_rejects_tampered_signature() {
        let (sk, vk) = make_test_key();
        let payload = test_payload("perpetual");
        let key = sign_payload(&sk, &payload);
        let stripped = key.strip_prefix("SCUA-").unwrap();
        let mut decoded = base32::decode(base32::Alphabet::RFC4648 { padding: true }, stripped).unwrap();
        let last = decoded.len() - 1;
        decoded[last] ^= 0xFF;
        let re_encoded = base32::encode(base32::Alphabet::RFC4648 { padding: true }, &decoded);
        let result = decode_and_verify_with_key(&format!("SCUA-{}", re_encoded), &vk);
        assert!(result.is_err());
    }

    #[test]
    fn test_rejects_wrong_product() {
        let (sk, vk) = make_test_key();
        let mut payload = test_payload("perpetual");
        payload.product = "OTHER".to_string();
        let key = sign_payload(&sk, &payload);
        let result = decode_and_verify_with_key(&key, &vk);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("desconocido"));
    }

    #[test]
    fn test_subscription_with_expiry() {
        let (sk, vk) = make_test_key();
        let future = chrono::Utc::now().timestamp() + 86400 * 30;
        let mut payload = test_payload("subscription");
        payload.expiry = Some(future);
        let key = sign_payload(&sk, &payload);
        let result = decode_and_verify_with_key(&key, &vk).unwrap();
        assert_eq!(result.license_type, "subscription");
        assert!(result.expiry.is_some());
    }

    #[test]
    fn test_tampered_payload() {
        let (sk, vk) = make_test_key();
        let payload = test_payload("perpetual");
        let payload_json = serde_json::to_vec(&payload).unwrap();
        let signature = sk.sign(&payload_json);
        let mut data = payload_json;
        data.extend_from_slice(signature.to_bytes().as_slice());
        data[0] ^= 0xFF;
        data[1] ^= 0xFF;
        let encoded = base32::encode(base32::Alphabet::RFC4648 { padding: true }, &data);
        let result = decode_and_verify_with_key(&format!("SCUA-{}", encoded), &vk);
        assert!(result.is_err());
    }

    #[test]
    fn test_empty_string() {
        let result = decode_and_verify("");
        assert!(result.is_err());
    }

    #[test]
    fn test_whitespace_trimmed() {
        let (sk, vk) = make_test_key();
        let payload = test_payload("perpetual");
        let key = sign_payload(&sk, &payload);
        let padded = format!("  {}  ", key);
        let result = decode_and_verify_with_key(&padded, &vk).unwrap();
        assert_eq!(result.product, "SCUA");
    }

    #[test]
    fn test_wrong_public_key() {
        let (sk, _vk) = make_test_key();
        let (_sk2, vk2) = make_test_key();
        let payload = test_payload("perpetual");
        let key = sign_payload(&sk, &payload);
        // Sign with sk, verify with vk2 — should fail
        let result = decode_and_verify_with_key(&key, &vk2);
        assert!(result.is_err());
    }
}
