FROM rust:1.99.1
LABEL local.repo="non7top/justthebar" local.purpose="windows-gnu release build" local.lifecycle="cache"
RUN rm -rf /var/lib/apt/lists/* && apt-get update && apt-get install -y --no-install-recommends gcc-mingw-w64-x86-64 && rm -rf /var/lib/apt/lists/*
RUN rustup target add x86_64-pc-windows-gnu
RUN mkdir -p /cache/cargo /cache/target && chmod 1777 /cache/cargo /cache/target
