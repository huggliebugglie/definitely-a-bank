use smart_contract_sdk::*;
use rust_decimal::Decimal;
use rust_decimal::prelude::*;
use std::collections::HashMap;
use chrono::{Datelike, Utc};

fn get_manifest() -> SmartContractManifest {
    SmartContractManifest {
        name: "Savings Account".to_string(),
        version: "1.0.0".to_string(),
        description: "Smart contract for savings account with interest calculation".to_string(),
        supported_hooks: vec![
            HookType::AccountActivation,
            HookType::PrePosting,
            HookType::PostPosting,
            HookType::ScheduledEvent,
        ],
        required_parameters: vec![
            ParameterDefinition {
                name: "interest_rate".to_string(),
                parameter_type: "decimal".to_string(),
                description: "Annual interest rate (as decimal, e.g., 0.02 for 2%)".to_string(),
                required: true,
                default_value: Some(serde_json::json!(0.02)),
            },
            ParameterDefinition {
                name: "minimum_balance".to_string(),
                parameter_type: "decimal".to_string(),
                description: "Minimum balance required".to_string(),
                required: false,
                default_value: Some(serde_json::json!(100.0)),
            },
            ParameterDefinition {
                name: "withdrawal_limit_daily".to_string(),
                parameter_type: "decimal".to_string(),
                description: "Maximum daily withdrawal amount".to_string(),
                required: false,
                default_value: Some(serde_json::json!(1000.0)),
            },
            ParameterDefinition {
                name: "withdrawal_limit_monthly".to_string(),
                parameter_type: "decimal".to_string(),
                description: "Maximum monthly withdrawal amount".to_string(),
                required: false,
                default_value: Some(serde_json::json!(5000.0)),
            },
        ],
        scheduled_events: vec![
            ScheduledEventDefinition {
                event_type: "interest_payment".to_string(),
                description: "Monthly interest payment".to_string(),
                schedule: "monthly".to_string(),
            },
            ScheduledEventDefinition {
                event_type: "interest_accrual".to_string(),
                description: "Daily interest accrual".to_string(),
                schedule: "daily".to_string(),
            },
        ],
    }
}

fn handle_hook(request: HookRequest) -> HookResponse {
    match request.hook_type {
        HookType::AccountActivation => handle_activation(request),
        HookType::PrePosting => handle_pre_posting(request),
        HookType::PostPosting => handle_post_posting(request),
        HookType::ScheduledEvent => handle_scheduled_event(request),
        _ => HookResponse {
            accepted: true,
            rejection_reason: None,
            directives: vec![],
            metadata: HashMap::new(),
        },
    }
}

fn handle_activation(request: HookRequest) -> HookResponse {
    let mut directives = vec![];
    
    let next_month = get_next_month_date();
    directives.push(Directive::ScheduleEvent(ScheduledEvent {
        id: format!("interest_payment_{}", next_month.format("%Y%m")),
        event_type: "interest_payment".to_string(),
        scheduled_for: next_month,
        parameters: HashMap::new(),
    }));
    
    let tomorrow = Utc::now() + chrono::Duration::days(1);
    directives.push(Directive::ScheduleEvent(ScheduledEvent {
        id: format!("interest_accrual_{}", tomorrow.format("%Y%m%d")),
        event_type: "interest_accrual".to_string(),
        scheduled_for: tomorrow,
        parameters: HashMap::new(),
    }));
    
    directives.push(Directive::SendNotification(Notification {
        recipient: request.context.account.customer_id.clone(),
        notification_type: "email".to_string(),
        subject: "Savings Account Activated".to_string(),
        body: "Your savings account has been successfully activated. Start saving today!".to_string(),
    }));
    
    HookResponse {
        accepted: true,
        rejection_reason: None,
        directives,
        metadata: HashMap::new(),
    }
}

fn handle_pre_posting(request: HookRequest) -> HookResponse {
    if let Ok(instruction) = serde_json::from_value::<PostingInstruction>(request.payload) {
        if instruction.from_account == request.context.account.id {
            let minimum_balance = request.context.parameters
                .get("minimum_balance")
                .and_then(|v| v.as_f64())
                .map(|f| Decimal::from_f64(f).unwrap_or(Decimal::from(100)))
                .unwrap_or(Decimal::from(100));
            
            let withdrawal_limit_daily = request.context.parameters
                .get("withdrawal_limit_daily")
                .and_then(|v| v.as_f64())
                .map(|f| Decimal::from_f64(f).unwrap_or(Decimal::from(1000)))
                .unwrap_or(Decimal::from(1000));
            
            if instruction.amount > withdrawal_limit_daily {
                return HookResponse {
                    accepted: false,
                    rejection_reason: Some(format!(
                        "Withdrawal amount ${} exceeds daily limit of ${}",
                        instruction.amount, withdrawal_limit_daily
                    )),
                    directives: vec![],
                    metadata: HashMap::new(),
                };
            }
            
            let mut metadata = HashMap::new();
            metadata.insert("withdrawal_amount".to_string(), instruction.amount.to_string());
            metadata.insert("withdrawal_date".to_string(), Utc::now().format("%Y-%m-%d").to_string());
            
            return HookResponse {
                accepted: true,
                rejection_reason: None,
                directives: vec![],
                metadata,
            };
        }
    }
    
    HookResponse {
        accepted: true,
        rejection_reason: None,
        directives: vec![],
        metadata: HashMap::new(),
    }
}

fn handle_post_posting(request: HookRequest) -> HookResponse {
    let mut metadata = HashMap::new();
    metadata.insert("transaction_processed".to_string(), "true".to_string());
    metadata.insert("processed_at".to_string(), Utc::now().to_rfc3339());
    
    HookResponse {
        accepted: true,
        rejection_reason: None,
        directives: vec![],
        metadata,
    }
}

fn handle_scheduled_event(request: HookRequest) -> HookResponse {
    if let Ok(event) = serde_json::from_value::<ScheduledEvent>(request.payload.clone()) {
        match event.event_type.as_str() {
            "interest_payment" => handle_interest_payment(request),
            "interest_accrual" => handle_interest_accrual(request),
            _ => HookResponse {
                accepted: true,
                rejection_reason: None,
                directives: vec![],
                metadata: HashMap::new(),
            },
        }
    } else {
        HookResponse {
            accepted: false,
            rejection_reason: Some("Invalid scheduled event".to_string()),
            directives: vec![],
            metadata: HashMap::new(),
        }
    }
}

fn handle_interest_payment(request: HookRequest) -> HookResponse {
    let interest_rate = request.context.parameters
        .get("interest_rate")
        .and_then(|v| v.as_f64())
        .map(|f| Decimal::from_f64(f).unwrap_or(Decimal::from_str("0.02").unwrap()))
        .unwrap_or(Decimal::from_str("0.02").unwrap());
    
    let monthly_rate = interest_rate / Decimal::from(12);
    
    let accrued_interest = request.context.parameters
        .get("accrued_interest")
        .and_then(|v| v.as_f64())
        .map(|f| Decimal::from_f64(f).unwrap_or(Decimal::ZERO))
        .unwrap_or(Decimal::ZERO);
    
    let mut directives = vec![];
    
    if accrued_interest > Decimal::ZERO {
        directives.push(Directive::PostTransaction(PostingInstruction {
            from_account: "INTEREST_ACCOUNT".to_string(),
            to_account: request.context.account.id.clone(),
            amount: accrued_interest.round_dp(2),
            currency: "USD".to_string(),
            description: "Monthly interest payment".to_string(),
        }));
        
        directives.push(Directive::UpdateParameter(
            "accrued_interest".to_string(),
            serde_json::json!(0.0),
        ));
    }
    
    let next_month = get_next_month_date();
    directives.push(Directive::ScheduleEvent(ScheduledEvent {
        id: format!("interest_payment_{}", next_month.format("%Y%m")),
        event_type: "interest_payment".to_string(),
        scheduled_for: next_month,
        parameters: HashMap::new(),
    }));
    
    directives.push(Directive::SendNotification(Notification {
        recipient: request.context.account.customer_id.clone(),
        notification_type: "email".to_string(),
        subject: "Interest Payment Credited".to_string(),
        body: format!("Interest of ${} has been credited to your savings account.", accrued_interest.round_dp(2)),
    }));
    
    HookResponse {
        accepted: true,
        rejection_reason: None,
        directives,
        metadata: HashMap::new(),
    }
}

fn handle_interest_accrual(request: HookRequest) -> HookResponse {
    let interest_rate = request.context.parameters
        .get("interest_rate")
        .and_then(|v| v.as_f64())
        .map(|f| Decimal::from_f64(f).unwrap_or(Decimal::from_str("0.02").unwrap()))
        .unwrap_or(Decimal::from_str("0.02").unwrap());
    
    let daily_rate = interest_rate / Decimal::from(365);
    
    let current_balance = request.context.parameters
        .get("current_balance")
        .and_then(|v| v.as_f64())
        .map(|f| Decimal::from_f64(f).unwrap_or(Decimal::ZERO))
        .unwrap_or(Decimal::ZERO);
    
    let daily_interest = current_balance * daily_rate;
    
    let accrued_interest = request.context.parameters
        .get("accrued_interest")
        .and_then(|v| v.as_f64())
        .map(|f| Decimal::from_f64(f).unwrap_or(Decimal::ZERO))
        .unwrap_or(Decimal::ZERO);
    
    let new_accrued = accrued_interest + daily_interest;
    
    let mut directives = vec![
        Directive::UpdateParameter(
            "accrued_interest".to_string(),
            serde_json::json!(new_accrued.to_f64()),
        ),
    ];
    
    let tomorrow = Utc::now() + chrono::Duration::days(1);
    directives.push(Directive::ScheduleEvent(ScheduledEvent {
        id: format!("interest_accrual_{}", tomorrow.format("%Y%m%d")),
        event_type: "interest_accrual".to_string(),
        scheduled_for: tomorrow,
        parameters: HashMap::new(),
    }));
    
    let mut metadata = HashMap::new();
    metadata.insert("daily_interest".to_string(), daily_interest.to_string());
    metadata.insert("total_accrued".to_string(), new_accrued.to_string());
    
    HookResponse {
        accepted: true,
        rejection_reason: None,
        directives,
        metadata,
    }
}

fn get_next_month_date() -> chrono::DateTime<chrono::Utc> {
    let now = Utc::now();
    let mut year = now.year();
    let mut month = now.month() + 1;
    
    if month > 12 {
        month = 1;
        year += 1;
    }
    
    chrono::NaiveDate::from_ymd_opt(year, month, 1)
        .unwrap()
        .and_hms_opt(0, 0, 0)
        .unwrap()
        .and_local_timezone(chrono::Utc)
        .unwrap()
}

smart_contract!(get_manifest(), handle_hook);