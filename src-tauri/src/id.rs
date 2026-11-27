use rand::RngCore;

/// Returns a 24-character hex id, matching the Go implementation.
pub fn new_id() -> String {
    let mut bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}
