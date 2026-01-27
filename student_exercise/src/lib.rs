use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use curve25519_dalek::{
    constants::RISTRETTO_BASEPOINT_POINT,
    ristretto::RistrettoPoint,
    scalar::Scalar,
};
use rand::{rngs::OsRng, RngCore};
use sha2::{Digest, Sha512};

pub const AES_NONCE_SIZE: usize = 12;

fn hash_to_scalar(data: &[u8]) -> Scalar {
    let mut hasher = Sha512::new();
    hasher.update(data);
    Scalar::from_hash(hasher)
}

#[derive(Debug, Clone)]
pub struct KeyPair {
    pub private_key: Scalar,
    pub public_key: RistrettoPoint,
}

impl KeyPair {
    pub fn generate() -> Self {
        let mut csprng = OsRng;
        let sk = Scalar::random(&mut csprng);
        let pk = RISTRETTO_BASEPOINT_POINT * sk;

        KeyPair {
            private_key: sk,
            public_key: pk,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ElGamalCiphertext {
    pub c1: RistrettoPoint,
    pub c2: Scalar,
}

impl ElGamalCiphertext {
    pub fn keygen() -> KeyPair {
        KeyPair::generate()
    }

    pub fn encrypt(message: &Scalar, public_key: &RistrettoPoint) -> ElGamalCiphertext {
        let mut csprng = OsRng;
        let r = Scalar::random(&mut csprng);

        let c1 = RISTRETTO_BASEPOINT_POINT * r;

        let shared_secret_point = r * public_key;
        let shared_secret_hash = hash_to_scalar(shared_secret_point.compress().as_bytes());
        let c2 = shared_secret_hash + message;

        ElGamalCiphertext { c1, c2 }
    }

    pub fn decrypt(ciphertext: &ElGamalCiphertext, private_key: &Scalar) -> Scalar {
        let shared_secret_point = private_key * ciphertext.c1;
        let shared_secret_hash = hash_to_scalar(shared_secret_point.compress().as_bytes());

        ciphertext.c2 - shared_secret_hash
    }
}

#[derive(Debug, Clone)]
pub struct AESCiphertext {
    pub nonce: [u8; AES_NONCE_SIZE],
    pub ciphertext: Vec<u8>,
}

impl AESCiphertext {
    pub fn keygen() -> Scalar {
        let mut csprng = OsRng;
        Scalar::random(&mut csprng)
    }

    pub fn encrypt(scalar_key: &Scalar, message: &[u8]) -> Result<AESCiphertext, String> {
        let key_bytes = scalar_key.to_bytes();
        let key = aes_gcm::Key::<Aes256Gcm>::from_slice(&key_bytes);
        let cipher = Aes256Gcm::new(key);

        let mut nonce_bytes = [0u8; AES_NONCE_SIZE];
        OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);

        let ciphertext_vec

        use serde::{Serialize, Deserialize, Serializer, Deserializer, ser::SerializeStruct};
use base64::{Engine, engine::general_purpose::STANDARD};

mod base64_serde {
    use super::*;
    pub fn serialize<S>(bytes: &[u8; 32], serializer: S) -> Result<S::Ok, S::Error>
    where S: Serializer {
        let s = STANDARD.encode(bytes);
        serializer.serialize_str(&s)
    }
    pub fn deserialize<'de, D>(deserializer: D) -> Result<[u8; 32], D::Error>
    where D: Deserializer<'de> {
        let s = String::deserialize(deserializer)?;
        let decoded = STANDARD.decode(s).map_err(serde::de::Error::custom)?;
        let mut arr = [0u8; 32];
        if decoded.len() != 32 { return Err(serde::de::Error::custom("Invalid length")); }
        arr.copy_from_slice(&decoded);
        Ok(arr)
    }
}

mod signature_serde {
    use super::*;
    pub fn serialize<S>(sig: &SchnorrSignature, serializer: S) -> Result<S::Ok, S::Error>
    where S: Serializer {
        let mut state = serializer.serialize_struct("SchnorrSignature", 2)?;
        let r_b64 = STANDARD.encode(sig.R.compress().to_bytes());
        let s_b64 = STANDARD.encode(sig.s.to_bytes());
        state.serialize_field("R", &r_b64)?;
        state.serialize_field("s", &s_b64)?;
        state.end()
    }
}

mod payload_serde {
    use super::*;
    pub fn serialize<S>(bytes: &Vec<u8>, serializer: S) -> Result<S::Ok, S::Error>
    where S: Serializer {
        let s = STANDARD.encode(bytes);
        serializer.serialize_str(&s)
    }
}

#[derive(Serialize, Debug, Clone)]
pub struct Message {
    pub version: u8,
    #[serde(with = "payload_serde")]
    pub payload: Vec<u8>,
    #[serde(with = "base64_serde")]
    pub recipient: [u8; 32],
    #[serde(with = "base64_serde")]
    pub sender: [u8; 32],
    #[serde(with = "signature_serde")]
    pub signature: SchnorrSignature,
}

impl Message {
    pub fn new(payload: Vec<u8>, sender: [u8; 32], recipient: [u8; 32]) -> Self {
        Message {
            version: 1,
            payload,
            sender,
            recipient,
            signature: SchnorrSignature {
                R: RISTRETTO_BASEPOINT_POINT,
                s: Scalar::ZERO,
            },
        }
    }

    pub fn encrypt(&mut self, elgamal_public_key: &RistrettoPoint) -> Result<(), String> {
        let msg_bytes = serde_json::to_vec(&self).map_err(|e| e.to_string())?;
        let hybrid_ciphertext = HybridCiphertext::hybrid_encrypt(&msg_bytes, elgamal_public_key)?;

        let mut new_payload = Vec::new();
        new_payload.extend_from_slice(hybrid_ciphertext.elgamal_ciphertext.c1.compress().as_bytes());
        new_payload.extend_from_slice(hybrid_ciphertext.elgamal_ciphertext.c2.as_bytes());
        new_payload.extend_from_slice(&hybrid_ciphertext.aes_ciphertext.nonce);
        new_payload.extend_from_slice(&hybrid_ciphertext.aes_ciphertext.ciphertext);

        self.payload = new_payload;
        self.version += 1;
        self.sender = [0u8; 32];
        self.recipient = *elgamal_public_key.compress().as_bytes();
        self.signature = SchnorrSignature { R: RISTRETTO_BASEPOINT_POINT, s: Scalar::ZERO };

        Ok(())
    }

    pub fn sign(&mut self, signing_key: &Scalar) {
        let vk = RISTRETTO_BASEPOINT_POINT * signing_key;
        let sigma = SchnorrSignature::sign(&self.payload, signing_key);
        self.signature = sigma;
        self.sender = *vk.compress().as_bytes();
    }

    pub fn to_file(&self, path: &str) -> Result<(), String> {
        let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
        serde_json::to_writer_pretty(file, self).map_err(|e| e.to_string())
    }
}

