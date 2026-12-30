# Contributing

Bug reports are welcome in English and Ukrainian. Say which system and Klats version you use and what the task was. Remove passwords and private paths from the output before posting it.

Before sending code, run `cargo test --workspace`. Every Ukrainian string needs an English pair in `crates/core/src/words.rs`. A frame around text means that one can type there, so output and labels have no frame. Klats never starts tasks by itself: changes that weaken this will not be accepted.

# Як випустити нову версію

1. Змінити версію в `Cargo.toml` і `crates/setup/Cargo.toml`, виконати `cargo check` в обох теках, щоб оновилися `Cargo.lock`. Дописати `CHANGELOG.md` і переписати `assets/news.txt` (рядки `uk` та `en`). Якщо змінилися бібліотеки, запустити `python3 tools/licenses.py`, а якщо вигляд, то `docs/shots.sh`.
2. Надіслати зміни на GitHub, відкрити **Actions → Release** і натиснути **Run workflow**. З'явиться чернетка випуску, її бачить лише автор.
3. Завантажити всі файли чернетки в одну порожню теку: `klats-setup.exe`, `klats.deb`, `klats-linux.tar.gz`, `klats-unsigned.apk`, `release.txt`. Те саме локально роблять `bash build.sh`, збірка APK і `python3 tools/release.py`, результат у `out/release`. Інсталятор перевірити на своєму комп'ютері: оновлення поверх старої версії, одне завдання через Claude.
4. Перетягнути цю теку в програму «Підпис» і ввести пароль. З'являться `klats.apk`, `Klats.sig`, `Klats-files.sig` і `SHA256SUMS.txt`: додати їх до чернетки, а `release.txt` і `klats-unsigned.apk` з неї прибрати. Після підпису жодного файла замінювати не можна. Відкриті ключі, основний і запасний, лежать в `assets/update.pub`, сертифікат Android вписано в `app/src/update.rs`.
5. Натиснути **Publish release**. Кнопки в README ведуть на останній випуск, міняти їх не треба.
