import os

fn main():
    payload = os.environ.get('REQUEST_PAYLOAD', '{}')
    print(f'🐍 [Python Isolate] Payload received: {payload}')

if __name__ == '__main__':
    main()