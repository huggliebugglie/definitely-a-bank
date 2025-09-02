use crate::domain::*;
use crate::error::Result;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use std::collections::BinaryHeap;
use std::sync::Arc;
use tokio::sync::RwLock;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ScheduledTask {
    pub id: Uuid,
    pub account_id: AccountId,
    pub event_type: String,
    pub scheduled_for: DateTime<Utc>,
    pub parameters: std::collections::HashMap<String, serde_json::Value>,
    pub retries: u32,
    pub max_retries: u32,
}

impl PartialEq for ScheduledTask {
    fn eq(&self, other: &Self) -> bool {
        self.scheduled_for == other.scheduled_for && self.id == other.id
    }
}

impl Eq for ScheduledTask {}

impl PartialOrd for ScheduledTask {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ScheduledTask {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.scheduled_for.cmp(&self.scheduled_for)
    }
}

#[async_trait]
pub trait Scheduler: Send + Sync {
    async fn schedule(&self, task: ScheduledTask) -> Result<()>;
    async fn cancel(&self, task_id: Uuid) -> Result<()>;
    async fn get_pending_tasks(&self, account_id: &AccountId) -> Result<Vec<ScheduledTask>>;
    async fn get_next_task(&self) -> Result<Option<ScheduledTask>>;
    async fn mark_completed(&self, task_id: Uuid) -> Result<()>;
    async fn mark_failed(&self, task_id: Uuid, error: String) -> Result<()>;
}

pub struct InMemoryScheduler {
    tasks: Arc<RwLock<BinaryHeap<ScheduledTask>>>,
    completed: Arc<RwLock<Vec<Uuid>>>,
    failed: Arc<RwLock<Vec<(Uuid, String)>>>,
}

impl InMemoryScheduler {
    pub fn new() -> Self {
        Self {
            tasks: Arc::new(RwLock::new(BinaryHeap::new())),
            completed: Arc::new(RwLock::new(Vec::new())),
            failed: Arc::new(RwLock::new(Vec::new())),
        }
    }
}

#[async_trait]
impl Scheduler for InMemoryScheduler {
    async fn schedule(&self, task: ScheduledTask) -> Result<()> {
        let mut tasks = self.tasks.write().await;
        tasks.push(task);
        Ok(())
    }
    
    async fn cancel(&self, task_id: Uuid) -> Result<()> {
        let mut tasks = self.tasks.write().await;
        let remaining: BinaryHeap<ScheduledTask> = tasks
            .drain()
            .filter(|t| t.id != task_id)
            .collect();
        *tasks = remaining;
        Ok(())
    }
    
    async fn get_pending_tasks(&self, account_id: &AccountId) -> Result<Vec<ScheduledTask>> {
        let tasks = self.tasks.read().await;
        let pending: Vec<ScheduledTask> = tasks
            .iter()
            .filter(|t| &t.account_id == account_id)
            .cloned()
            .collect();
        Ok(pending)
    }
    
    async fn get_next_task(&self) -> Result<Option<ScheduledTask>> {
        let mut tasks = self.tasks.write().await;
        let now = Utc::now();
        
        if let Some(task) = tasks.peek() {
            if task.scheduled_for <= now {
                return Ok(tasks.pop());
            }
        }
        
        Ok(None)
    }
    
    async fn mark_completed(&self, task_id: Uuid) -> Result<()> {
        let mut completed = self.completed.write().await;
        completed.push(task_id);
        Ok(())
    }
    
    async fn mark_failed(&self, task_id: Uuid, error: String) -> Result<()> {
        let mut failed = self.failed.write().await;
        failed.push((task_id, error));
        Ok(())
    }
}

pub struct SchedulerService {
    scheduler: Arc<dyn Scheduler>,
    contract_executor: Option<Arc<contracts::hooks::HookExecutor>>,
    running: Arc<RwLock<bool>>,
}

impl SchedulerService {
    pub fn new(scheduler: Arc<dyn Scheduler>) -> Self {
        Self {
            scheduler,
            contract_executor: None,
            running: Arc::new(RwLock::new(false)),
        }
    }
    
    pub fn with_contract_executor(mut self, executor: Arc<contracts::hooks::HookExecutor>) -> Self {
        self.contract_executor = Some(executor);
        self
    }
    
    pub async fn start(&self) {
        let mut running = self.running.write().await;
        *running = true;
        drop(running);
        
        let scheduler = self.scheduler.clone();
        let contract_executor = self.contract_executor.clone();
        let running = self.running.clone();
        
        tokio::spawn(async move {
            while *running.read().await {
                if let Ok(Some(task)) = scheduler.get_next_task().await {
                    if let Some(executor) = &contract_executor {
                        let event = contracts::interface::ScheduledEvent {
                            id: task.id.to_string(),
                            event_type: task.event_type.clone(),
                            scheduled_for: task.scheduled_for,
                            parameters: task.parameters.clone(),
                        };
                        
                        let context = contracts::interface::SmartContractContext {
                            account: core::domain::Account {
                                id: task.account_id.clone(),
                                customer_id: CustomerId::new(),
                                product_id: ProductId("unknown".to_string()),
                                status: AccountStatus::Active,
                                opened_at: Utc::now(),
                                closed_at: None,
                                parameters: std::collections::HashMap::new(),
                                metadata: std::collections::HashMap::new(),
                            },
                            effective_date: Utc::now(),
                            parameters: task.parameters.clone(),
                        };
                        
                        let hook_request = contracts::interface::HookRequest {
                            hook_type: contracts::interface::HookType::ScheduledEvent,
                            context,
                            payload: serde_json::to_value(&event).unwrap(),
                        };
                        
                        match executor.execute_hook(hook_request).await {
                            Ok(response) => {
                                if response.accepted {
                                    let _ = scheduler.mark_completed(task.id).await;
                                } else {
                                    let _ = scheduler.mark_failed(
                                        task.id,
                                        response.rejection_reason.unwrap_or_else(|| "Unknown".to_string())
                                    ).await;
                                }
                            }
                            Err(e) => {
                                let _ = scheduler.mark_failed(task.id, e.to_string()).await;
                            }
                        }
                    } else {
                        let _ = scheduler.mark_completed(task.id).await;
                    }
                }
                
                tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
            }
        });
    }
    
    pub async fn stop(&self) {
        let mut running = self.running.write().await;
        *running = false;
    }
}

use contracts;
use core;