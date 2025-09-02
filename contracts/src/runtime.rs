use core::error::{CoreError, Result};
use std::sync::Arc;
use wasmtime::*;
use wasmtime_wasi::WasiCtxBuilder;

pub struct WasmRuntime {
    engine: Engine,
    module: Module,
    store: Store<WasmState>,
}

struct WasmState {
    wasi: wasmtime_wasi::WasiCtx,
    memory: Option<Memory>,
}

impl WasmRuntime {
    pub async fn new(wasm_bytes: &[u8]) -> Result<Self> {
        let mut config = Config::new();
        config.wasm_threads(false);
        config.async_support(true);
        
        let engine = Engine::new(&config)
            .map_err(|e| CoreError::SmartContractError(format!("Failed to create engine: {}", e)))?;
        
        let module = Module::new(&engine, wasm_bytes)
            .map_err(|e| CoreError::SmartContractError(format!("Failed to create module: {}", e)))?;
        
        let wasi = WasiCtxBuilder::new()
            .inherit_stdio()
            .build();
        
        let mut store = Store::new(&engine, WasmState {
            wasi,
            memory: None,
        });
        
        Ok(Self {
            engine,
            module,
            store,
        })
    }
    
    pub async fn call_function(&self, function_name: &str, input: &[u8]) -> Result<Vec<u8>> {
        let mut store = Store::new(&self.engine, WasmState {
            wasi: WasiCtxBuilder::new().build(),
            memory: None,
        });
        
        let instance = Instance::new(&mut store, &self.module, &[])
            .map_err(|e| CoreError::SmartContractError(format!("Failed to instantiate: {}", e)))?;
        
        let memory = instance
            .get_memory(&mut store, "memory")
            .ok_or_else(|| CoreError::SmartContractError("Memory export not found".to_string()))?;
        
        store.data_mut().memory = Some(memory);
        
        let alloc_fn = instance
            .get_typed_func::<u32, u32>(&mut store, "alloc")
            .map_err(|e| CoreError::SmartContractError(format!("Alloc function not found: {}", e)))?;
        
        let input_len = input.len() as u32;
        let input_ptr = alloc_fn.call(&mut store, input_len)
            .map_err(|e| CoreError::SmartContractError(format!("Failed to allocate memory: {}", e)))?;
        
        memory.write(&mut store, input_ptr as usize, input)
            .map_err(|e| CoreError::SmartContractError(format!("Failed to write to memory: {}", e)))?;
        
        let func = instance
            .get_typed_func::<(u32, u32), u32>(&mut store, function_name)
            .map_err(|e| CoreError::SmartContractError(format!("Function {} not found: {}", function_name, e)))?;
        
        let result_ptr = func.call(&mut store, (input_ptr, input_len))
            .map_err(|e| CoreError::SmartContractError(format!("Function call failed: {}", e)))?;
        
        let result_len_bytes = self.read_memory(&mut store, &memory, result_ptr, 4)?;
        let result_len = u32::from_le_bytes([
            result_len_bytes[0],
            result_len_bytes[1],
            result_len_bytes[2],
            result_len_bytes[3],
        ]);
        
        let result = self.read_memory(&mut store, &memory, result_ptr + 4, result_len)?;
        
        Ok(result)
    }
    
    fn read_memory(&self, store: &mut Store<WasmState>, memory: &Memory, offset: u32, len: u32) -> Result<Vec<u8>> {
        let mut buffer = vec![0u8; len as usize];
        memory.read(store, offset as usize, &mut buffer)
            .map_err(|e| CoreError::SmartContractError(format!("Failed to read memory: {}", e)))?;
        Ok(buffer)
    }
}

pub struct ContractInstance {
    runtime: Arc<WasmRuntime>,
    manifest: crate::interface::SmartContractManifest,
}

impl ContractInstance {
    pub async fn new(wasm_bytes: &[u8]) -> Result<Self> {
        let runtime = WasmRuntime::new(wasm_bytes).await?;
        
        let manifest_bytes = runtime.call_function("get_manifest", &[]).await?;
        let manifest: crate::interface::SmartContractManifest = serde_json::from_slice(&manifest_bytes)
            .map_err(|e| CoreError::SerializationError(e))?;
        
        Ok(Self {
            runtime: Arc::new(runtime),
            manifest,
        })
    }
    
    pub fn manifest(&self) -> &crate::interface::SmartContractManifest {
        &self.manifest
    }
    
    pub async fn execute(&self, request: &crate::interface::HookRequest) -> Result<crate::interface::HookResponse> {
        let input = serde_json::to_vec(request)
            .map_err(|e| CoreError::SerializationError(e))?;
        
        let output = self.runtime.call_function("execute_hook", &input).await?;
        
        let response = serde_json::from_slice(&output)
            .map_err(|e| CoreError::SerializationError(e))?;
        
        Ok(response)
    }
}