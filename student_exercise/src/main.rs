mod aes;
mod elgamal;
mod hybrid_enc;
mod keys;
mod message;
mod schnorr;
mod serializers;

use crate::message::Message;
use crate::schnorr::SchnorrSignature;
use base64::{Engine, engine::general_purpose::STANDARD};
use curve25519_dalek::ristretto::CompressedRistretto;
use curve25519_dalek::scalar::Scalar;
use std::fs;

fn load_scalar_key(path: &str) -> Scalar {
    let content = fs::read_to_string(path).unwrap_or_else(|_| panic!("Could not read {}", path));
    let bytes = STANDARD.decode(content.trim()).expect("Failed to decode base64 key");
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&bytes);
    Scalar::from_bits(arr)
}

fn load_public_key(path: &str) -> curve25519_dalek::ristretto::RistrettoPoint {
    let content = fs::read_to_string(path).unwrap_or_else(|_| panic!("Could not read {}", path));
    let bytes = STANDARD.decode(content.trim()).expect("Failed to decode base64 key");
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&bytes);
    CompressedRistretto(arr).decompress().expect("Invalid Ristretto point")
}

fn main() {
    let signing_key_scalar = load_scalar_key("signing_key.txt");
    let encryption_key_point = load_public_key("encryption_key.txt");

    // 2. Create Message
    let group_id = "Group ID: 123456"; // REPLACE WITH YOUR ID
    let payload = group_id.as_bytes().to_vec();

    // Default/Empty addresses for initial creation
    let default_addr = CompressedRistretto([0u8; 32]);
    let empty_sig = SchnorrSignature::emty_signature();

    let mut message = Message::new(1, payload, default_addr, default_addr, empty_sig);

    println!("Original Payload: {:?}", String::from_utf8_lossy(&message.payload));

    // 3. Encrypt
    message.encrypt(&encryption_key_point).expect("Encryption failed");
    println!("Message Encrypted.");

    // 4. Sign
    message.sign(&signing_key_scalar);
    println!("Message Signed.");

    // 5. Save
    message.to_file("signed_encrypted_message.json").expect("Failed to write file");
    println!("Saved to signed_encrypted_message.json");
}