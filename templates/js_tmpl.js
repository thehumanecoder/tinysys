const payload = typeof process !== 'undefined' ? process.env.REQUEST_PAYLOAD : '{}';
console.log(`🟨 [JS Isolate] Payload received: ${payload}`);