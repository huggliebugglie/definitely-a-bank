use crate::interface::*;
use core::domain::*;
use core::error::Result;
use async_trait::async_trait;

#[async_trait]
pub trait SmartContractHooks: Send + Sync {
    async fn pre_posting(&self, context: &SmartContractContext, posting: &PostingBatch) -> Result<HookResponse>;
    
    async fn post_posting(&self, context: &SmartContractContext, transactions: &[Transaction]) -> Result<HookResponse>;
    
    async fn account_activation(&self, context: &SmartContractContext) -> Result<HookResponse>;
    
    async fn account_closure(&self, context: &SmartContractContext) -> Result<HookResponse>;
    
    async fn scheduled_event(&self, context: &SmartContractContext, event: &ScheduledEvent) -> Result<HookResponse>;
    
    async fn parameter_change(
        &self, 
        context: &SmartContractContext,
        parameter_name: &str,
        old_value: &serde_json::Value,
        new_value: &serde_json::Value,
    ) -> Result<HookResponse>;
}

pub struct HookExecutor {
    runtime: crate::runtime::WasmRuntime,
}

impl HookExecutor {
    pub fn new(runtime: crate::runtime::WasmRuntime) -> Self {
        Self { runtime }
    }
    
    pub async fn execute_hook(&self, request: HookRequest) -> Result<HookResponse> {
        let serialized_request = serde_json::to_vec(&request)
            .map_err(|e| core::error::CoreError::SerializationError(e))?;
        
        let result = self.runtime.call_function("execute_hook", &serialized_request).await?;
        
        let response: HookResponse = serde_json::from_slice(&result)
            .map_err(|e| core::error::CoreError::SerializationError(e))?;
        
        Ok(response)
    }
    
    pub async fn validate_posting(
        &self,
        context: &SmartContractContext,
        posting: &PostingBatch,
    ) -> Result<bool> {
        let request = HookRequest {
            hook_type: HookType::PrePosting,
            context: context.clone(),
            payload: serde_json::to_value(posting)
                .map_err(|e| core::error::CoreError::SerializationError(e))?,
        };
        
        let response = self.execute_hook(request).await?;
        Ok(response.accepted)
    }
    
    pub async fn handle_account_activation(&self, account: &Account) -> Result<Vec<Directive>> {
        let context = SmartContractContext {
            account: account.clone(),
            effective_date: chrono::Utc::now(),
            parameters: account.parameters.clone(),
        };
        
        let request = HookRequest {
            hook_type: HookType::AccountActivation,
            context,
            payload: serde_json::Value::Null,
        };
        
        let response = self.execute_hook(request).await?;
        Ok(response.directives)
    }
}