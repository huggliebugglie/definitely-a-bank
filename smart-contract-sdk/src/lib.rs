use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartContractContext {
    pub account: Account,
    pub effective_date: chrono::DateTime<chrono::Utc>,
    pub parameters: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub customer_id: String,
    pub product_id: String,
    pub status: String,
    pub opened_at: chrono::DateTime<chrono::Utc>,
    pub parameters: HashMap<String, serde_json::Value>,
    pub metadata: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HookType {
    PrePosting,
    PostPosting,
    AccountActivation,
    AccountClosure,
    ScheduledEvent,
    ParameterChange,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookRequest {
    pub hook_type: HookType,
    pub context: SmartContractContext,
    pub payload: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookResponse {
    pub accepted: bool,
    pub rejection_reason: Option<String>,
    pub directives: Vec<Directive>,
    pub metadata: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Directive {
    PostTransaction(PostingInstruction),
    UpdateParameter(String, serde_json::Value),
    ScheduleEvent(ScheduledEvent),
    SendNotification(Notification),
    UpdateMetadata(HashMap<String, String>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostingInstruction {
    pub from_account: String,
    pub to_account: String,
    pub amount: rust_decimal::Decimal,
    pub currency: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledEvent {
    pub id: String,
    pub event_type: String,
    pub scheduled_for: chrono::DateTime<chrono::Utc>,
    pub parameters: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Notification {
    pub recipient: String,
    pub notification_type: String,
    pub subject: String,
    pub body: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartContractManifest {
    pub name: String,
    pub version: String,
    pub description: String,
    pub supported_hooks: Vec<HookType>,
    pub required_parameters: Vec<ParameterDefinition>,
    pub scheduled_events: Vec<ScheduledEventDefinition>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParameterDefinition {
    pub name: String,
    pub parameter_type: String,
    pub description: String,
    pub required: bool,
    pub default_value: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledEventDefinition {
    pub event_type: String,
    pub description: String,
    pub schedule: String,
}

#[macro_export]
macro_rules! smart_contract {
    ($manifest:expr, $handler:expr) => {
        #[no_mangle]
        pub extern "C" fn alloc(size: u32) -> u32 {
            let mut buf = Vec::with_capacity(size as usize);
            let ptr = buf.as_mut_ptr();
            std::mem::forget(buf);
            ptr as u32
        }

        #[no_mangle]
        pub extern "C" fn get_manifest(_: u32, _: u32) -> u32 {
            let manifest = $manifest;
            let serialized = serde_json::to_vec(&manifest).unwrap();
            let len = serialized.len() as u32;
            let ptr = alloc(len + 4);
            
            unsafe {
                let len_bytes = len.to_le_bytes();
                std::ptr::copy_nonoverlapping(len_bytes.as_ptr(), ptr as *mut u8, 4);
                std::ptr::copy_nonoverlapping(serialized.as_ptr(), (ptr + 4) as *mut u8, len as usize);
            }
            
            ptr
        }

        #[no_mangle]
        pub extern "C" fn execute_hook(ptr: u32, len: u32) -> u32 {
            let input = unsafe {
                std::slice::from_raw_parts(ptr as *const u8, len as usize)
            };
            
            let request: HookRequest = serde_json::from_slice(input).unwrap();
            let response = $handler(request);
            
            let serialized = serde_json::to_vec(&response).unwrap();
            let result_len = serialized.len() as u32;
            let result_ptr = alloc(result_len + 4);
            
            unsafe {
                let len_bytes = result_len.to_le_bytes();
                std::ptr::copy_nonoverlapping(len_bytes.as_ptr(), result_ptr as *mut u8, 4);
                std::ptr::copy_nonoverlapping(serialized.as_ptr(), (result_ptr + 4) as *mut u8, result_len as usize);
            }
            
            result_ptr
        }
    };
}

pub mod validation {
    use rust_decimal::Decimal;
    
    pub fn validate_positive_amount(amount: Decimal) -> Result<(), String> {
        if amount <= Decimal::ZERO {
            Err("Amount must be positive".to_string())
        } else {
            Ok(())
        }
    }
    
    pub fn validate_interest_rate(rate: Decimal) -> Result<(), String> {
        if rate < Decimal::ZERO || rate > Decimal::ONE {
            Err("Interest rate must be between 0 and 1".to_string())
        } else {
            Ok(())
        }
    }
}