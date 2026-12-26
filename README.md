# Solana Level 1: токен-программа на Anchor

Решение итоговых заданий курса Superteam KZ «Solana для разработчиков». Основа: [starter-проект](https://github.com/SuperteamKZ/education).

| Задание | Ветка | Что добавлено |
| --- | --- | --- |
| 1 | `task/01-tests` | тесты всех инструкций токен-программы |
| 2 | `task/02-burn` | инструкция `burn_tokens` |
| 3 | `task/03-escrow` | программа `programs/escrow` |

Каждая следующая ветка продолжает предыдущую.

## Версии

| Инструмент | Версия |
| --- | --- |
| Anchor CLI и crates | 1.1.2 |
| Solana CLI | 3.1.10 |
| Rust | 1.89.0 (`rust-toolchain.toml`) |
| LiteSVM | 0.10.0 |

Токены в тестах создаются через Token-2022. Код программы использует `anchor_spl::token_interface`, переводы идут только через `transfer_checked`.

## Запуск

```bash
anchor build --ignore-keys
cargo test --workspace --locked
```

`--ignore-keys` нужен, потому что keypair программы намеренно не хранится в Git. Тесты загружают `.so` из `target/deploy`, поэтому сборка идёт первой.

Ожидаемый результат: сборка без ошибок, все тесты со статусом `ok`, `0 failed`. Те же команды выполняет GitHub Actions (`.github/workflows/ci.yml`).

## Токен-программа

| Инструкция | Что делает |
| --- | --- |
| `create_token` | создаёт mint с заданными decimals и authority |
| `create_token_account` | создаёт associated token account владельца |
| `mint_tokens` | выпускает токены, подписывает mint authority |
| `transfer_tokens` | переводит токены через `transfer_checked` |
| `burn_tokens` | сжигает токены владельца через `burn_checked` |

### Проверки `burn_tokens`

Все проверки выполняет программа, непроверенных аккаунтов (`UncheckedAccount`) в инструкции нет.

| Аккаунт | Ограничение | Ошибка |
| --- | --- | --- |
| `authority` | `Signer` | 3010 `AccountNotSigner` |
| `mint` | `mut`, `mint::token_program = token_program` | 2022 `ConstraintMintTokenProgram` |
| `token_account` | `mut`, `token::mint = mint` | 2014 `ConstraintTokenMint` |
| `token_account` | `token::authority = authority` | 2015 `ConstraintTokenOwner` |
| `token_account` | `token::token_program = token_program` | 2021 `ConstraintTokenTokenProgram` |
| `token_program` | `Interface<TokenInterface>`: только Token Program или Token-2022 | 3008 `InvalidProgramId` |

В обработчике проверяются `amount > 0` (6000 `AmountMustBePositive`) и достаточный баланс (6002 `InsufficientBalance`). Decimals для `burn_checked` берутся из mint, а не от клиента.

Сжигать может только владелец token account. Delegate намеренно не поддерживается.

## Escrow

`programs/escrow` блокирует токены отправителя до завершения или отмены сделки.

### Архитектура

| Аккаунт | Адрес | Назначение |
| --- | --- | --- |
| `EscrowState` | PDA `[b"escrow", sender, deal_id (u64 LE)]` | условия и статус одной сделки |
| Vault | PDA `[b"vault", escrow]` | token account этой сделки, authority: PDA `EscrowState` |

`EscrowState` хранит `sender`, `receiver`, `mint`, `amount`, `deal_id`, `bump` и `status`. Приватного ключа у vault нет: токены из него может перевести только программа с seeds этой сделки.

| Инструкция | Подписывает | Действие |
| --- | --- | --- |
| `initialize(deal_id, amount)` | sender | создаёт state и пустой vault |
| `deposit()` | sender | переводит в vault ровно `amount` |
| `release()` | sender | отправляет токены в ATA receiver, закрывает vault и state |
| `cancel()` | sender | возвращает токены sender, закрывает vault и state |

Все переводы идут через `token_interface::transfer_checked`. Rent обоих аккаунтов возвращается sender. ATA получателя должен существовать до `release`: его можно создать в той же транзакции.

### State machine

```mermaid
stateDiagram-v2
    [*] --> Created: initialize
    Created --> Funded: deposit
    Created --> Cancelled: cancel
    Funded --> Released: release
    Funded --> Cancelled: cancel
    Released --> [*]
    Cancelled --> [*]
```

Все переходы описаны в одной функции `EscrowStatus::can_become`. Статус меняется до CPI. `Released` и `Cancelled` конечные: аккаунты закрываются в той же инструкции, поэтому повторный вызов получает `AccountNotInitialized`. История сделок остаётся в событиях `DealStatusChanged`.

### Threat model

| Угроза | Защита |
| --- | --- |
| Чужой подписант забирает или отменяет сделку | `Signer` и `has_one = sender` |
| Подмена receiver или его token account | `has_one = receiver` и ATA именно этого receiver |
| Подмена mint или token program | `has_one = mint`, `mint::token_program`, `token::mint` |
| Подмена vault или общий vault | отдельный PDA на сделку, проверка seeds, mint и authority |
| Повторные deposit, release, cancel | проверка статуса и закрытие аккаунтов |
| Повторный `deal_id` | `init` отклоняет уже занятый PDA |
| Vault создан заранее, чтобы сорвать сделку | vault является PDA программы, а не ATA |
| Лишние токены в vault мешают его закрыть | при закрытии переводится весь баланс, а не только `amount` |
| Mint с опасными расширениями Token-2022 | разрешены только mint без расширений или с metadata |
| Пришло меньше, чем `amount` | после перевода программа сверяет прирост баланса vault |

Известные ограничения:

- После закрытия сделки тот же sender может снова использовать её `deal_id`. Две открытые сделки с одним id невозможны, а новая начинается с пустого vault. Клиенту лучше не повторять id.
- Release зависит только от sender. Арбитра и срока действия у сделки нет, поэтому receiver доверяет sender.
- Freeze authority у mint может заморозить vault. Эмитенту токена нужно доверять, как и при обычном хранении.
- Токены, отправленные в vault напрямую, достанутся тому, кому уйдёт сделка: receiver при `release`, sender при `cancel`.
- Код учебный и не проходил аудит.

## Тесты

### Токен-программа

Каждый негативный тест проверяет точный код ошибки и то, что mint и token accounts не изменились ни на байт.

| Файл | Успешный сценарий | Отказы |
| --- | --- | --- |
| `create_token.rs` | decimals, mint и freeze authority, supply, программа-владелец | повторное создание того же mint |
| `create_token_account.rs` | owner, mint, token program, нулевой баланс | token program не от этого mint |
| `mint_tokens.rs` | рост баланса получателя и supply | нулевая сумма, чужой authority, другой mint |
| `transfer_tokens.rs` | оба баланса изменились, supply прежний | нулевая сумма, чужой authority, другой mint (в `mint` и в `destination`), одинаковые source и destination |
| `burn_tokens.rs` | баланс и supply уменьшились на одну сумму, сжигание всего баланса | нулевая сумма, чужой authority, нет подписи, другой mint, недостаточный баланс, чужая token program |

Общий код тестов каждой программы лежит в её `tests/common/mod.rs`.

Одинаковые source и destination Anchor 1.x отклоняет сам (`ConstraintDuplicateMutableAccount`, 2040), ещё до собственной проверки программы `SourceEqualsDestination`. Тест фиксирует именно это поведение.

### Escrow

Негативные тесты так же проверяют точный код ошибки и неизменность state, vault, обоих token accounts и баланса sender.

| Файл | Что проверяет |
| --- | --- |
| `end_to_end.rs` | release и cancel от начала до конца, возврат rent до лампорта, cancel до депозита, изоляция сделок, лишние токены в vault, работа с обычным Token Program |
| `initialize.rs` | нулевая сумма, receiver равен sender, повторный `deal_id`, нет подписи, чужие PDA, опасные расширения mint |
| `deposit.rs` | повторный депозит, недостаточный баланс, неверный подписант, чужой token account, другой mint, чужой vault, другая token program |
| `release.rs` | release до депозита, неверный подписант, подмена receiver, ATA, mint, vault и token program, любые действия после release |
| `cancel.rs` | неверный подписант, возврат чужому владельцу, подмена mint, vault и token program, любые действия после cancel |

### Результат

| Пакет | Пройдено | Ошибок |
| --- | --- | --- |
| `solana-level-1-token-starter` | 24 | 0 |
| `escrow` | 42 | 0 |

## Безопасность

В репозитории нет keypair, seed phrase и `.env`: `target/`, `.keys/` и `*.json` исключены через `.gitignore`. Правила описаны в [SECURITY.md](SECURITY.md).
