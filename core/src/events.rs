use crate::domain::*;
use crate::error::Result;
use async_trait::async_trait;
use rdkafka::config::ClientConfig;
use rdkafka::producer::{FutureProducer, FutureRecord};
use rdkafka::consumer::{StreamConsumer, Consumer};
use rdkafka::Message;
use rdkafka::message::BorrowedMessage;
use futures::StreamExt;
use std::sync::Arc;
use std::time::Duration;

#[async_trait]
pub trait EventPublisher: Send + Sync {
    async fn publish(&self, event: Event) -> Result<()>;
    async fn publish_batch(&self, events: Vec<Event>) -> Result<()>;
}

#[async_trait]
pub trait EventSubscriber: Send + Sync {
    async fn subscribe(&self, topics: &[&str]) -> Result<()>;
    async fn process_events<F>(&self, handler: F) -> Result<()>
    where
        F: Fn(Event) -> Result<()> + Send + Sync;
}

pub struct KafkaEventPublisher {
    producer: FutureProducer,
    default_topic: String,
}

impl KafkaEventPublisher {
    pub fn new(brokers: &str, default_topic: String) -> Result<Self> {
        let producer: FutureProducer = ClientConfig::new()
            .set("bootstrap.servers", brokers)
            .set("message.timeout.ms", "5000")
            .set("queue.buffering.max.messages", "10000")
            .set("queue.buffering.max.ms", "100")
            .create()
            .map_err(|e| crate::error::CoreError::InternalError(format!("Kafka producer error: {}", e)))?;
        
        Ok(Self {
            producer,
            default_topic,
        })
    }
    
    fn get_topic_for_event(&self, event: &Event) -> String {
        match &event.event_type {
            EventType::AccountOpened => "account.opened".to_string(),
            EventType::AccountClosed => "account.closed".to_string(),
            EventType::TransactionPosted => "transaction.posted".to_string(),
            EventType::BalanceUpdated => "balance.updated".to_string(),
            EventType::ProductParameterChanged => "product.parameter.changed".to_string(),
            EventType::ScheduledEventTriggered => "scheduled.event.triggered".to_string(),
            EventType::SmartContractExecuted => "smart.contract.executed".to_string(),
        }
    }
}

#[async_trait]
impl EventPublisher for KafkaEventPublisher {
    async fn publish(&self, event: Event) -> Result<()> {
        let topic = self.get_topic_for_event(&event);
        let key = event.aggregate_id.clone();
        let payload = serde_json::to_string(&event)?;
        
        let record = FutureRecord::to(&topic)
            .key(&key)
            .payload(&payload);
        
        self.producer
            .send(record, Duration::from_secs(5))
            .await
            .map_err(|(e, _)| crate::error::CoreError::InternalError(format!("Failed to publish event: {}", e)))?;
        
        Ok(())
    }
    
    async fn publish_batch(&self, events: Vec<Event>) -> Result<()> {
        for event in events {
            self.publish(event).await?;
        }
        Ok(())
    }
}

pub struct KafkaEventSubscriber {
    consumer: Arc<StreamConsumer>,
}

impl KafkaEventSubscriber {
    pub fn new(brokers: &str, group_id: &str) -> Result<Self> {
        let consumer: StreamConsumer = ClientConfig::new()
            .set("bootstrap.servers", brokers)
            .set("group.id", group_id)
            .set("enable.auto.commit", "true")
            .set("auto.commit.interval.ms", "1000")
            .set("session.timeout.ms", "6000")
            .set("enable.partition.eof", "false")
            .create()
            .map_err(|e| crate::error::CoreError::InternalError(format!("Kafka consumer error: {}", e)))?;
        
        Ok(Self {
            consumer: Arc::new(consumer),
        })
    }
}

#[async_trait]
impl EventSubscriber for KafkaEventSubscriber {
    async fn subscribe(&self, topics: &[&str]) -> Result<()> {
        self.consumer
            .subscribe(topics)
            .map_err(|e| crate::error::CoreError::InternalError(format!("Failed to subscribe: {}", e)))?;
        Ok(())
    }
    
    async fn process_events<F>(&self, handler: F) -> Result<()>
    where
        F: Fn(Event) -> Result<()> + Send + Sync,
    {
        let mut stream = self.consumer.stream();
        
        while let Some(message) = stream.next().await {
            match message {
                Ok(msg) => {
                    if let Some(payload) = msg.payload() {
                        match serde_json::from_slice::<Event>(payload) {
                            Ok(event) => {
                                if let Err(e) = handler(event) {
                                    tracing::error!("Error processing event: {}", e);
                                }
                            }
                            Err(e) => {
                                tracing::error!("Failed to deserialize event: {}", e);
                            }
                        }
                    }
                }
                Err(e) => {
                    tracing::error!("Kafka error: {}", e);
                }
            }
        }
        
        Ok(())
    }
}

pub struct EventStore {
    publisher: Arc<dyn EventPublisher>,
}

impl EventStore {
    pub fn new(publisher: Arc<dyn EventPublisher>) -> Self {
        Self { publisher }
    }
    
    pub async fn append(&self, event: Event) -> Result<()> {
        self.publisher.publish(event).await
    }
    
    pub async fn append_batch(&self, events: Vec<Event>) -> Result<()> {
        self.publisher.publish_batch(events).await
    }
    
    pub fn create_event(event_type: EventType, aggregate_id: String, payload: serde_json::Value) -> Event {
        Event {
            id: uuid::Uuid::new_v4(),
            event_type,
            aggregate_id,
            payload,
            occurred_at: chrono::Utc::now(),
            metadata: std::collections::HashMap::new(),
        }
    }
}