# Файл развёртывания реестра

Сценарии развёртывания пишут после установки реестра в сеть один файл на каждую сеть. По этому файлу платформа находит реестр: из него читают оба декодера событий, сервис публикации, наблюдение и проверка записи в API. Формат согласован с платформой 26.11.2026, версия формата - `spectre.registry-deployment/1`.

## Имя файла

`deployments/<сеть>.json`, где сеть записана в виде CAIP-2, а двоеточие заменено дефисом (Windows не разрешает двоеточие в именах файлов).

| Сеть | Файл |
| --- | --- |
| Anvil | `deployments/eip155-31337.json` |
| Sepolia | `deployments/eip155-11155111.json` |
| Основная сеть Ethereum | `deployments/eip155-1.json` |
| Surfpool | `deployments/solana-localnet.json` |
| Devnet | `deployments/solana-EtWTRABZaYq6iMfeYKouRu166VU2xqa1.json` |
| Основная сеть Solana | `deployments/solana-5eykt4UsFv8P8NJdTREpY1vzqKqZKvdp.json` |

## Общие правила

- UTF-8, переводы строк LF, ровно один объект JSON, лишние и повторяющиеся ключи запрещены.
- Числа u64 записываются строками.
- Ключей, адресов узлов и других секретов в файле нет.
- Платформа отклоняет файл, если сеть внутри не совпадает с именем файла или хеш ABI (IDL) не совпадает с тем, под который собран её код.
- Файл основной сети платформа принимает только при включённом переключателе `REGISTRY_ALLOW_MAINNET`. По умолчанию он выключен, включает автор.

## Ethereum

```json
{
  "format": "spectre.registry-deployment/1",
  "chain": "eip155:11155111",
  "family": "evm",
  "registryChainId": "11155111",
  "registry": "0x…",
  "implementation": null,
  "deployTx": "0x…",
  "deployBlock": "7000000",
  "deployBlockHash": "0x…",
  "abiSha256": "…",
  "contractVersion": "registry-v1.0.0"
}
```

- `registryChainId` равен chainid сети.
- `implementation` всегда `null`: прокси нет (решение Р-7). Файл с другим значением платформа отклоняет.
- `deployBlock` - с этого блока начинают декодер и наблюдение.
- `abiSha256` - SHA-256 точных байтов файла `interfaces/evm/AssessmentRegistry.abi.json`, в шестнадцатеричной записи без префикса.

## Solana

```json
{
  "format": "spectre.registry-deployment/1",
  "chain": "solana:localnet",
  "family": "solana",
  "registryChainId": "104",
  "genesisHash": "…",
  "programId": "…",
  "configPda": "…",
  "eventAuthority": "…",
  "deployTx": "…",
  "deploySlot": "1000",
  "idlSha256": "…",
  "contractVersion": "registry-v1.0.0"
}
```

- `registryChainId` - число, которое программа получила при инициализации и проверяет при каждой публикации: 101 - основная сеть, 103 - devnet. Для локальной сети сценарий записывает значение, переданное при инициализации; принято 104, чтобы оно не совпадало ни с одной публичной сетью.
- `genesisHash` обязателен для локальной сети.
- `configPda` - PDA с сидом `"registry"`, `eventAuthority` - PDA, который Anchor использует для `emit_cpi!`. Платформа вычисляет оба из `programId` и отклоняет файл при расхождении.
- `deploySlot` - с этого слота начинает наблюдение.
- `idlSha256` - SHA-256 точных байтов файла IDL программы.

## Что делают сценарии развёртывания

Сценарий развёртывания (`forge script` для Ethereum, сценарий Anchor для Solana) после установки и проверки состояния (требование К10) записывает файл и выводит его путь. Файлы публичных сетей коммитятся в репозиторий. В основную сеть сценарий развёртывает только по явному указанию автора.
