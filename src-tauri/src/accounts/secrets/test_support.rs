use std::collections::HashMap;

use super::*;

/// A source with no secrets: every lookup finds nothing.
pub struct NoSecrets;

impl SecretSource for NoSecrets {
    fn get(&self, _provider: &str) -> Option<Secret> {
        None
    }
}

pub struct MemorySecrets(pub HashMap<String, String>);

impl MemorySecrets {
    pub fn dummy() -> Self {
        Self(HashMap::from([(
            "dummy".to_string(),
            "sk-dummy-0123456789".to_string(),
        )]))
    }
}

impl SecretSource for MemorySecrets {
    fn get(&self, provider: &str) -> Option<Secret> {
        self.0.get(provider).map(Secret::new)
    }
}
