# modules/python_api.py
import os
import json
import sys

def main():
    print("🐍 [tinysys-container] Python API sandbox context initialized.")
    
    # Extract data provided dynamically by the generic host route gateway
    raw_payload = os.environ.get("REQUEST_PAYLOAD", "{}")
    
    try:
        data = json.loads(raw_payload)
    except Exception:
        data = {}

    # Extract query/body variables 
    user_name = data.get("username", "anonymous")
    action = data.get("action", "ping")
    
    # Process core business logic inside the isolate container
    response_payload = {
        "status": "success",
        "msg": f"Hello {user_name}! Your action '{action}' was processed securely.",
        "runtime_isolation": "WebAssembly Isolate (tinysys)",
        "host_filesystem_accessible": os.path.exists("/sandbox_data")
    }
    
    # Output structural result back across boundaries to the host loop
    print(f"RESULT_BODY: {json.dumps(response_payload)}")

if __name__ == "__main__":
    main()