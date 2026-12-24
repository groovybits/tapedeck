.PHONY: all wasm test browser
all:
	cargo build --locked
wasm:
	sh scripts/build-wasm.sh
test: all
	cargo test --locked
	python3 -IB scripts/test-history.py
	node web/check-wasm.cjs
	sh scripts/test-minio.sh
browser: all
	node web/test.cjs
