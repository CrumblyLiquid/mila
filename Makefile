build:
	cargo build
	mkdir -p ./build
	cp ./target/debug/mila ./build

clean:
	rm a.ir
	rm a.s
	rm a.out
