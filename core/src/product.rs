use crate::domain::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductDefinition {
    pub id: ProductId,
    pub name: String,
    pub description: String,
    pub product_type: ProductType,
    pub smart_contract_path: String,
    pub parameters: ProductParameters,
    pub features: Vec<ProductFeature>,
    pub metadata: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ProductType {
    Loan,
    Mortgage,
    Deposit,
    CurrentAccount,
    SavingsAccount,
    CreditCard,
    RevolvingCredit,
    Wallet,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductParameters {
    pub currency: Currency,
    pub minimum_balance: Option<Decimal>,
    pub maximum_balance: Option<Decimal>,
    pub interest_rate: Option<InterestRate>,
    pub fees: Vec<Fee>,
    pub limits: HashMap<String, Limit>,
    pub custom_parameters: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterestRate {
    pub rate_type: InterestRateType,
    pub base_rate: Decimal,
    pub margin: Option<Decimal>,
    pub calculation_method: InterestCalculationMethod,
    pub compounding_frequency: Option<CompoundingFrequency>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum InterestRateType {
    Fixed,
    Variable,
    Tiered,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum InterestCalculationMethod {
    Simple,
    Compound,
    Daily365,
    Daily360,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CompoundingFrequency {
    Daily,
    Monthly,
    Quarterly,
    Annually,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fee {
    pub fee_type: FeeType,
    pub amount: Money,
    pub frequency: Option<FeeFrequency>,
    pub trigger: Option<FeeTrigger>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum FeeType {
    AccountMaintenance,
    Transaction,
    Overdraft,
    EarlyRepayment,
    LatePayment,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum FeeFrequency {
    OneTime,
    Daily,
    Weekly,
    Monthly,
    Quarterly,
    Annually,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum FeeTrigger {
    AccountOpen,
    Transaction,
    BalanceThreshold,
    TimeElapsed,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Limit {
    pub limit_type: LimitType,
    pub value: Decimal,
    pub period: Option<LimitPeriod>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum LimitType {
    DailyWithdrawal,
    DailyDeposit,
    SingleTransaction,
    MonthlyTransaction,
    Custom(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum LimitPeriod {
    Daily,
    Weekly,
    Monthly,
    Annually,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ProductFeature {
    Overdraft,
    ChequeBook,
    DebitCard,
    CreditCard,
    OnlineBanking,
    MobileBanking,
    InternationalTransfers,
    StandingOrders,
    DirectDebits,
    Custom(String),
}

use rust_decimal::Decimal;