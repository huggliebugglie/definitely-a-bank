use smart_contract_sdk::*;
use rust_decimal::Decimal;
use rust_decimal::prelude::*;
use std::collections::HashMap;
use chrono::{Datelike, Utc};

fn get_manifest() -> SmartContractManifest {
    SmartContractManifest {
        name: "Business Loan".to_string(),
        version: "1.0.0".to_string(),
        description: "Smart contract for business loan products with monthly repayments".to_string(),
        supported_hooks: vec![
            HookType::AccountActivation,
            HookType::PrePosting,
            HookType::ScheduledEvent,
        ],
        required_parameters: vec![
            ParameterDefinition {
                name: "loan_amount".to_string(),
                parameter_type: "decimal".to_string(),
                description: "Principal loan amount".to_string(),
                required: true,
                default_value: None,
            },
            ParameterDefinition {
                name: "interest_rate".to_string(),
                parameter_type: "decimal".to_string(),
                description: "Annual interest rate (as decimal, e.g., 0.05 for 5%)".to_string(),
                required: true,
                default_value: None,
            },
            ParameterDefinition {
                name: "term_months".to_string(),
                parameter_type: "integer".to_string(),
                description: "Loan term in months".to_string(),
                required: true,
                default_value: None,
            },
            ParameterDefinition {
                name: "repayment_day".to_string(),
                parameter_type: "integer".to_string(),
                description: "Day of month for repayments (1-28)".to_string(),
                required: false,
                default_value: Some(serde_json::json!(1)),
            },
        ],
        scheduled_events: vec![
            ScheduledEventDefinition {
                event_type: "monthly_repayment".to_string(),
                description: "Monthly loan repayment".to_string(),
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
    let loan_amount = request.context.parameters
        .get("loan_amount")
        .and_then(|v| v.as_f64())
        .map(|f| Decimal::from_f64(f).unwrap_or(Decimal::ZERO))
        .unwrap_or(Decimal::ZERO);
    
    let mut directives = vec![];
    
    directives.push(Directive::PostTransaction(PostingInstruction {
        from_account: "FUNDING_ACCOUNT".to_string(),
        to_account: request.context.account.id.clone(),
        amount: loan_amount,
        currency: "USD".to_string(),
        description: "Loan disbursement".to_string(),
    }));
    
    let repayment_day = request.context.parameters
        .get("repayment_day")
        .and_then(|v| v.as_u64())
        .unwrap_or(1) as u32;
    
    let next_repayment = calculate_next_repayment_date(repayment_day);
    
    directives.push(Directive::ScheduleEvent(ScheduledEvent {
        id: format!("repayment_{}", next_repayment.format("%Y%m")),
        event_type: "monthly_repayment".to_string(),
        scheduled_for: next_repayment,
        parameters: HashMap::new(),
    }));
    
    directives.push(Directive::SendNotification(Notification {
        recipient: request.context.account.customer_id.clone(),
        notification_type: "email".to_string(),
        subject: "Business Loan Activated".to_string(),
        body: format!("Your business loan of ${} has been disbursed. First repayment is due on {}.", 
                     loan_amount, next_repayment.format("%Y-%m-%d")),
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
        if instruction.to_account == request.context.account.id {
            return HookResponse {
                accepted: true,
                rejection_reason: None,
                directives: vec![],
                metadata: HashMap::new(),
            };
        }
        
        return HookResponse {
            accepted: false,
            rejection_reason: Some("Withdrawals not allowed from loan account".to_string()),
            directives: vec![],
            metadata: HashMap::new(),
        };
    }
    
    HookResponse {
        accepted: true,
        rejection_reason: None,
        directives: vec![],
        metadata: HashMap::new(),
    }
}

fn handle_scheduled_event(request: HookRequest) -> HookResponse {
    if let Ok(event) = serde_json::from_value::<ScheduledEvent>(request.payload.clone()) {
        match event.event_type.as_str() {
            "monthly_repayment" => handle_monthly_repayment(request),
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

fn handle_monthly_repayment(request: HookRequest) -> HookResponse {
    let monthly_payment = calculate_monthly_payment(&request.context.parameters);
    
    let mut directives = vec![];
    
    directives.push(Directive::PostTransaction(PostingInstruction {
        from_account: request.context.account.id.clone(),
        to_account: "REPAYMENT_ACCOUNT".to_string(),
        amount: monthly_payment,
        currency: "USD".to_string(),
        description: "Monthly loan repayment".to_string(),
    }));
    
    let repayment_day = request.context.parameters
        .get("repayment_day")
        .and_then(|v| v.as_u64())
        .unwrap_or(1) as u32;
    
    let next_repayment = calculate_next_repayment_date(repayment_day);
    
    directives.push(Directive::ScheduleEvent(ScheduledEvent {
        id: format!("repayment_{}", next_repayment.format("%Y%m")),
        event_type: "monthly_repayment".to_string(),
        scheduled_for: next_repayment,
        parameters: HashMap::new(),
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
        .map(|f| Decimal::from_f64(f).unwrap_or(Decimal::ZERO))
        .unwrap_or(Decimal::ZERO);
    
    let daily_rate = interest_rate / Decimal::from(365);
    
    let mut metadata = HashMap::new();
    metadata.insert("daily_interest_rate".to_string(), daily_rate.to_string());
    metadata.insert("accrual_date".to_string(), Utc::now().format("%Y-%m-%d").to_string());
    
    HookResponse {
        accepted: true,
        rejection_reason: None,
        directives: vec![],
        metadata,
    }
}

fn calculate_monthly_payment(parameters: &HashMap<String, serde_json::Value>) -> Decimal {
    let loan_amount = parameters
        .get("loan_amount")
        .and_then(|v| v.as_f64())
        .map(|f| Decimal::from_f64(f).unwrap_or(Decimal::ZERO))
        .unwrap_or(Decimal::ZERO);
    
    let interest_rate = parameters
        .get("interest_rate")
        .and_then(|v| v.as_f64())
        .map(|f| Decimal::from_f64(f).unwrap_or(Decimal::ZERO))
        .unwrap_or(Decimal::ZERO);
    
    let term_months = parameters
        .get("term_months")
        .and_then(|v| v.as_u64())
        .unwrap_or(12);
    
    let monthly_rate = interest_rate / Decimal::from(12);
    
    if monthly_rate == Decimal::ZERO {
        return loan_amount / Decimal::from(term_months);
    }
    
    let one = Decimal::ONE;
    let compound = (one + monthly_rate).powd(Decimal::from(term_months));
    let payment = loan_amount * monthly_rate * compound / (compound - one);
    
    payment.round_dp(2)
}

fn calculate_next_repayment_date(day: u32) -> chrono::DateTime<chrono::Utc> {
    let now = Utc::now();
    let mut year = now.year();
    let mut month = now.month();
    
    if now.day() >= day {
        month += 1;
        if month > 12 {
            month = 1;
            year += 1;
        }
    }
    
    let day = std::cmp::min(day, days_in_month(year, month));
    
    chrono::NaiveDate::from_ymd_opt(year, month, day)
        .unwrap()
        .and_hms_opt(9, 0, 0)
        .unwrap()
        .and_local_timezone(chrono::Utc)
        .unwrap()
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => if is_leap_year(year) { 29 } else { 28 },
        _ => 30,
    }
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

smart_contract!(get_manifest(), handle_hook);