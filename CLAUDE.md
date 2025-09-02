## Core Banking Platform

Create a core banking platform to be used by a bank focused on SMB lending.
Read the following web page for an idea of feature set: https://www.thoughtmachine.net/vault-core

Note:
* Write it in Rust.
* WASM should be used for dynamically loading "smart contracts", where a smart contract defines the behaviour of a product within the system e.g. a business-loan product, a home-loan product, a savings product etc.
* There will be hooks in the smart contract for dealing with account activation, scheduled events, and pre/post hooks for validating postings made to the core.
* Kafka should be used for event streaming.

Use your best judgement. Write code. YOLO.
