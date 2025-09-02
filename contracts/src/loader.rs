use crate::runtime::ContractInstance;
use core::error::{CoreError, Result};
use std::collections::HashMap;
use std::path::Path;
use tokio::sync::RwLock;

pub struct ContractLoader {
    contracts: RwLock<HashMap<String, ContractInstance>>,
    contract_paths: RwLock<HashMap<String, String>>,
}

impl ContractLoader {
    pub fn new() -> Self {
        Self {
            contracts: RwLock::new(HashMap::new()),
            contract_paths: RwLock::new(HashMap::new()),
        }
    }
    
    pub async fn load_contract(&self, product_id: &str, wasm_path: &str) -> Result<()> {
        let wasm_bytes = tokio::fs::read(wasm_path).await
            .map_err(|e| CoreError::SmartContractError(format!("Failed to read WASM file: {}", e)))?;
        
        let instance = ContractInstance::new(&wasm_bytes).await?;
        
        let mut contracts = self.contracts.write().await;
        let mut paths = self.contract_paths.write().await;
        
        contracts.insert(product_id.to_string(), instance);
        paths.insert(product_id.to_string(), wasm_path.to_string());
        
        Ok(())
    }
    
    pub async fn reload_contract(&self, product_id: &str) -> Result<()> {
        let paths = self.contract_paths.read().await;
        let wasm_path = paths.get(product_id)
            .ok_or_else(|| CoreError::ProductNotFound(product_id.to_string()))?
            .clone();
        drop(paths);
        
        self.load_contract(product_id, &wasm_path).await
    }
    
    pub async fn get_contract(&self, product_id: &str) -> Result<ContractInstance> {
        let contracts = self.contracts.read().await;
        contracts.get(product_id)
            .cloned()
            .ok_or_else(|| CoreError::ProductNotFound(product_id.to_string()))
    }
    
    pub async fn list_contracts(&self) -> Vec<String> {
        let contracts = self.contracts.read().await;
        contracts.keys().cloned().collect()
    }
}

impl Clone for ContractInstance {
    fn clone(&self) -> Self {
        Self {
            runtime: self.runtime.clone(),
            manifest: self.manifest.clone(),
        }
    }
}