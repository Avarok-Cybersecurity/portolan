//! Business logic: it names ports, never vendors.

pub trait ObjectStore {
    fn put(&self, key: &str, body: &[u8]) -> Result<String, String>;
}
