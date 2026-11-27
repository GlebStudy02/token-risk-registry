# Реализация реестра на Solidity (`evm/`)

Реализация спецификации `spec/requirements.md` для сети Ethereum (EVM) на базе Foundry.

## Закреплённые версии

- `solc`: `0.8.39` (профиль `evm/foundry.toml`, `evm_version = "osaka"`, `optimizer = true`, `optimizer_runs = 200`, `isolate = true`)
- `OpenZeppelin Contracts`: `v5.7.0` (субмодуль `evm/lib/openzeppelin-contracts`)
- `forge-std`: `v1.17.0` (субмодуль `evm/lib/forge-std`)
- Зерно фаззинга и инвариантов: `seed = "0x53706563747265526567697374727931"`, `runs = 256`, `depth = 50`

## Сборка и проверка

```bash
cd evm
forge build
forge test -vv
forge coverage --report summary
forge snapshot --check
slither . --exclude-dependencies
aderyn .
```

## Экспорт ABI

```bash
cd evm
forge inspect AssessmentRegistry abi --json | jq '.' > ../interfaces/evm/AssessmentRegistry.abi.json
```

## Развёртывание на локальном Anvil

```bash
anvil --port 8545 --hardfork osaka &
cd evm
RPC_URL=http://127.0.0.1:8545 \
INITIAL_ADMIN=0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266 \
./script/deploy.sh --private-key 0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80
```

Сценарий развёртывает контракт через `forge script --broadcast`, проверяет состояние в сети (код контракта, администратор, пауза, преемник, идентификатор сети) и записывает файл развёртывания `deployments/eip155-31337.json` по формату `interfaces/deployment-file.md`.
