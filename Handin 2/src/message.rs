use crate::hybrid_enc::HybridCiphertext;
use crate::keys::KeyPair;
use crate::schnorr::SchnorrSignature;
use crate::serializers::*;
use curve25519_dalek::ristretto::{CompressedRistretto, RistrettoPoint};
use curve25519_dalek::scalar::Scalar;
use serde::{Deserialize, Serialize};
use serde_json;
use std::fs::File;
use std::io::Read;
use curve25519_dalek::constants::RISTRETTO_BASEPOINT_POINT;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub version: u8, // The version number of the message (1 byte)

    #[serde(
        serialize_with = "serialize_base64",
        deserialize_with = "deserialize_base64"
    )]
    pub payload: Vec<u8>, // The message content (or payload) stored as a Base64-encoded string in JSON.
    #[serde(
        serialize_with = "serialize_fixed_base64",
        deserialize_with = "deserialize_fixed_base64"
    )]
    pub recipient: [u8; 32], // The recipient's identifier (stored as Vec<u8> to serialize easily)
    #[serde(
        serialize_with = "serialize_fixed_base64",
        deserialize_with = "deserialize_fixed_base64"
    )]
    pub sender: [u8; 32], // The recipient's identifier (stored as Vec<u8> to serialize easily)
    #[serde(
        serialize_with = "serialize_schnorr_signature",
        deserialize_with = "deserialize_schnorr_signature"
    )]
    pub signature: SchnorrSignature,
}

impl Message {
    /// Creates a new message with a version, payload, and recipient (CompressedRistretto converted to Vec<u8>)
    pub fn new(
        version: u8,
        payload: Vec<u8>,
        sender: CompressedRistretto,
        recipient: CompressedRistretto,
        signature: SchnorrSignature,
    ) -> Self {
        Message {
            version,
            payload,
            sender: sender.to_bytes(),
            recipient: recipient.to_bytes(),
            signature,
        }
    }

    /// Writes the message to a JSON file
    pub fn to_file(&self, filepath: &str) -> std::io::Result<()> {
        let file = File::create(filepath)?;
        serde_json::to_writer_pretty(file, &self)?; // Write JSON in a human-readable format
        Ok(())
    }

    pub fn from_file(filepath: &str) -> std::io::Result<Message> {
        let mut file = File::open(filepath)?;
        let mut contents = String::new();
        file.read_to_string(&mut contents)?;
        let message: Message = serde_json::from_str(&contents)?;
        Ok(message)
    }

    /// Encrypts the whole message using hybrid encryption
    pub fn encrypt(&mut self, elgamal_public_key: &RistrettoPoint) -> Result<(), String> {
        //First serialise the message as Serialize(msg)
        let serialized_msg = serialize_message_to_bytes(self)?;

        //Define hybrid ciphertext
        let hybrid_ciphertext: HybridCiphertext =
            HybridCiphertext::encrypt(&serialized_msg, elgamal_public_key)?;

        //Update payload
        self.payload = hybrid_ciphertext.serialize();

        //Update msg.version with +1
        self.version += 1;

        //msg.sender <- default_sender
        self.sender = [0u8; 32];

        //Set msg.recipient to pk
        self.recipient = *elgamal_public_key.compress().as_bytes();

        //Set msg.signature as empty
        self.signature = SchnorrSignature::empty_signature();

        Ok(())
    }

    /// Decrypts the payload using hybrid decryption, sets version back to 0
    pub fn decrypt(&mut self, elgamal_private_key: &Scalar) -> Result<(), String> {
        //Define hybrid ciphertext as msg.payload
        let payload = &self.payload;
        
        let hybrid_ciphertext = HybridCiphertext::deserialize(payload)?;

        //Define plaintext as decrypted payload
        let plaintext = hybrid_ciphertext.decrypt(elgamal_private_key)?;

        //Define decrypted message as deserialised plaintext
        let decrypted_msg = deserialize_message_from_bytes(&plaintext)?;

        //Set version
        self.version = decrypted_msg.version;

        //Set payload
        self.payload = decrypted_msg.payload;

        //Set sender
        self.sender = decrypted_msg.sender;

        //Set recipient
        self.recipient = decrypted_msg.recipient;

        //Set signature
        self.signature = decrypted_msg.signature;

        Ok(())
    }

    // signs the payload using Schnorr signatures, sets the signing public key as sender
    pub fn sign(&mut self, signing_key: &Scalar) {
        //Set verifyer key as vk = sk * g
        //where g is the RISTRETTO_BASEPOINT_POINT

        let vk = signing_key * RISTRETTO_BASEPOINT_POINT;

        //Define msg as msg.payload
        let msg = &self.payload;

        //Define signature by sk and msg
        let sig = SchnorrSignature::sign(&msg, signing_key);

        //Set signature to sig
        self.signature = sig;

        //Set sender to vk
        self.sender = vk.compress().to_bytes();
    }

    pub fn verify(&self) -> bool {
        //Set vk as msg.sender
        let vk = CompressedRistretto(self.sender).decompress();
        //Verify
        let sig = &self.signature;
        let msg = &self.payload;
        if let Some(vk) = vk {
            //return Verify(vk, msg.payload, msg.signature)
            SchnorrSignature::verify(sig, msg, &vk)
        } else {
            // Invalid public key format
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curve25519_dalek::ristretto::RistrettoPoint;
    use rand::rngs::OsRng;

    #[test]
    fn test_message_creation() {
        // Create a sample payload and recipient
        let payload = b"Hello, this is a message!".to_vec();
        let mut csprng = OsRng;
        let recipient = RistrettoPoint::random(&mut csprng).compress();

        // Create a new message
        let version: u8 = 1;
        let message = Message::new(
            version,
            payload.clone(),
            recipient,
            recipient,
            SchnorrSignature::empty_signature(),
        );

        // Check if the fields match
        assert_eq!(message.version, version);
        assert_eq!(message.payload, payload);
        assert_eq!(message.recipient, recipient.to_bytes());

        // Display the message
        //message.display();
    }

    #[test]
    fn test_message_encryption_and_decryption() {
        // Sample message to encrypt
        let payload = b"Hello, hybrid encryption!".to_vec();

        // Generate ElGamal keypair
        let keypair = KeyPair::generate();

        // Create a new message with version 0
        let mut message = Message::new(
            0,
            payload.clone(),
            keypair.public_key.compress(),
            keypair.public_key.compress(),
            SchnorrSignature::empty_signature(),
        );

        // Encrypt the message
        message
            .encrypt(&keypair.public_key)
            .expect("Encryption failed");

        // Ensure the message version is 1 after encryption
        assert_eq!(message.version, 1, "Version should be 1 after encryption");

        // Ensure the payload is not the same as the original (it should be encrypted)
        assert_ne!(
            message.payload, payload,
            "Encrypted payload should not match the original payload"
        );

        // Decrypt the message
        message
            .decrypt(&keypair.private_key)
            .expect("Decryption failed");

        // Ensure the message version is back to 0 after decryption
        assert_eq!(message.version, 0, "Version should be 0 after decryption");

        // Ensure the decrypted message matches the original payload
        assert_eq!(
            message.payload, payload,
            "Decrypted payload should match the original payload"
        );
    }
}
