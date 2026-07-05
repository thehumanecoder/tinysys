package main

import (
	"fmt"
	"os"
)

fn main() {
	fmt.Printf("🐹 [Go Isolate] Payload received: %s\n", os.Getenv("REQUEST_PAYLOAD"))
}