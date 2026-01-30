mod aes;
mod elgamal;
mod hybrid_enc;
mod keys;
mod message;
mod schnorr;
mod serializers;

use crate::keys::KeyPair;
use crate::message::Message;
use crate::schnorr::SchnorrSignature;

fn main() {
    // load the signing key
    let signing_key = KeyPair::sk_from_file("signing_key.txt").expect("Failed to read signing key!");

    // load the encryption public key
    let encryption_key = KeyPair::pk_from_file("encryption_key.txt").expect("Failed to read encryption key!");

    let content = b"Group ID: 213";
    
    // create a new message
    let mut message = Message::new(
        0,
        content.to_vec(),
        encryption_key.compress(),
        encryption_key.compress(),
        SchnorrSignature::empty_signature(),
    ); 
    
    // encrypt the message
    message.encrypt(&encryption_key).expect("failed to encrypt the message");
    
    // sign the message
    message.sign(&signing_key);
    let _ = message.to_file("signed_encrypted_message.json");

    let loaded_message = Message::from_file("signed_encrypted_message.json").expect("Failed to load message from file");

    let vrfy = loaded_message.verify();

    if !vrfy {
        println!("Signature verification failed!");
        return;
    }
    println!("Signature verified successfully!");
    
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_end_to_end() {

    let elgamal_keypair = KeyPair::generate();
    let enc_key = elgamal_keypair.public_key;
    let dec_key = elgamal_keypair.private_key;
    let signing_key = KeyPair::generate().private_key;
    let content = b"Ok, lets hope this gives us full points :)".to_vec();

    // create a new message
    let mut message = Message::new(
        0,
        content,
        enc_key.compress(),
        enc_key.compress(),
        SchnorrSignature::empty_signature(),
    ); 
    let _ = message.to_file("test_orginal_message.json");


    message.encrypt(&enc_key).expect("failed to encrypt the message");
    message.sign(&signing_key);
    let _ = message.to_file("signed_encrypted_message.json");


    let mut loaded_message = Message::from_file("signed_encrypted_message.json").expect("Failed to load message from file");

    assert!(loaded_message.verify(), "Signature verification failed!");

    loaded_message.decrypt(&dec_key).expect("Failed to decrypt the message");

    let dec_payload_str = String::from_utf8(loaded_message.payload.clone()).expect("Failed to convert payload dec to string");
    let og_message = Message::from_file("test_orginal_message.json").expect("Failed to load original message from file");
    let expected_payload = String::from_utf8(og_message.payload.clone()).expect("Failed to convert payload original to string");
    assert_eq!(dec_payload_str, expected_payload, "Decrypted payload does not match the original");
    }
}
