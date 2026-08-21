//! Cerebrum-compatible durable execution-context registry for Apta.
//!
//! The current platform FlowRegistry joins keys with `:`, while the current collection
//! storage runtime rejects that character. This applet publishes the same WIDL methods and
//! uses a validated underscore-delimited composite key instead.

use serde::{Deserialize, Serialize};
use weil_macros::{WeilType, constructor, mutate, query, smart_contract};
use weil_rs::collections::{WeilId, map::WeilMap};

const MAX_COMPONENT_LENGTH: usize = 128;

trait AptaMortgageFlowRegistry {
    fn new() -> Result<Self, String>
    where
        Self: Sized;
    async fn get_execution_context(&self, namespace: String, flow_id: String) -> Option<String>;
    async fn persist_execution_context(
        &mut self,
        namespace: String,
        flow_id: String,
        ctx: String,
    ) -> Result<(), String>;
    async fn delete_context(&mut self, namespace: String, flow_id: String) -> Result<(), String>;
}

#[derive(Serialize, Deserialize, WeilType)]
pub struct AptaFlowRegistryState {
    registry: WeilMap<String, String>,
}

#[smart_contract]
impl AptaMortgageFlowRegistry for AptaFlowRegistryState {
    #[constructor]
    fn new() -> Result<Self, String> {
        Ok(Self {
            registry: WeilMap::new(WeilId(0)),
        })
    }

    #[query]
    async fn get_execution_context(&self, namespace: String, flow_id: String) -> Option<String> {
        composite_key(&namespace, &flow_id)
            .ok()
            .and_then(|key| self.registry.get(&key))
    }

    #[mutate]
    async fn persist_execution_context(
        &mut self,
        namespace: String,
        flow_id: String,
        ctx: String,
    ) -> Result<(), String> {
        if ctx.is_empty() {
            return Err("execution context cannot be empty".into());
        }
        self.registry
            .insert(composite_key(&namespace, &flow_id)?, ctx)
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    #[mutate]
    async fn delete_context(&mut self, namespace: String, flow_id: String) -> Result<(), String> {
        self.registry.remove(&composite_key(&namespace, &flow_id)?);
        Ok(())
    }
}

fn composite_key(namespace: &str, flow_id: &str) -> Result<String, String> {
    for (name, component) in [("namespace", namespace), ("flow_id", flow_id)] {
        if component.is_empty() || component.len() > MAX_COMPONENT_LENGTH {
            return Err(format!("{name} has an invalid length"));
        }
        if !component
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        {
            return Err(format!("{name} contains a reserved character"));
        }
    }
    Ok(format!("{namespace}_{flow_id}"))
}

#[cfg(test)]
mod tests {
    use super::composite_key;

    #[test]
    fn creates_platform_safe_keys() {
        assert_eq!(
            composite_key("aptamortgage", "apta-app_demo_001-decision-v19").unwrap(),
            "aptamortgage_apta-app_demo_001-decision-v19"
        );
    }

    #[test]
    fn rejects_the_reserved_separator_used_by_the_platform_registry() {
        assert!(composite_key("apta:mortgage", "flow-1").is_err());
        assert!(composite_key("aptamortgage", "flow:1").is_err());
    }
}
