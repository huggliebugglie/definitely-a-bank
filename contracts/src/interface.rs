use core::domain::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartContractContext {
    pub account: Account,
    pub effective_date: chrono::DateTime<chrono::Utc>,
    pub parameters: HashMap<String, serde_json::Value>,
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
pub struct ScheduledEvent {
    pub id: String,
    pub event_type: String,
    pub scheduled_for: chrono::DateTime<chrono::Utc>,
    pub parameters: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Notification {
    pub recipient: String,
    pub notification_type: NotificationType,
    pub subject: String,
    pub body: String,
    pub metadata: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NotificationType {
    Email,
    SMS,
    Push,
    InApp,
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
    pub parameter_type: ParameterType,
    pub description: String,
    pub required: bool,
    pub default_value: Option<serde_json::Value>,
    pub validation: Option<ParameterValidation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ParameterType {
    String,
    Number,
    Boolean,
    Date,
    Money,
    Array,
    Object,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParameterValidation {
    pub min: Option<serde_json::Value>,
    pub max: Option<serde_json::Value>,
    pub pattern: Option<String>,
    pub allowed_values: Option<Vec<serde_json::Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledEventDefinition {
    pub event_type: String,
    pub description: String,
    pub schedule: EventSchedule,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EventSchedule {
    Once(chrono::DateTime<chrono::Utc>),
    Daily { hour: u32, minute: u32 },
    Weekly { day: u32, hour: u32, minute: u32 },
    Monthly { day: u32, hour: u32, minute: u32 },
    Cron(String),
}