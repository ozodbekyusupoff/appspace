# AppSpace

Windows dasturlarini nomi bo'yicha topib, bitta tugma bilan o'rnatadi. Rust va [NSH](https://nsh.dev) 0.11.1 da yozilgan.

Manbalar: winget, Microsoft Store, Chocolatey, Scoop, GitHub. Ularning hech birining dasturi kerak emas: fayl to'g'ridan-to'g'ri yuklanadi, xeshi tekshiriladi va jim rejimda o'rnatiladi.

Interfeys uch tilda (inglizcha, ruscha, o'zbekcha); o'rnatilgan dasturlarni o'chiradi ham.

```sh
nsh run                       # yoki: cargo run
cargo test                    # yadro va interfeys testlari
cargo test --test live -- --ignored --nocapture   # haqiqiy manbalar bilan

# Windows .exe (macOS/Linux'dan; mingw-w64 kerak)
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

O'rnatish faqat Windows'da ishlaydi (10 1809 yoki yangiroq). Qidiruv va interfeys macOS va Linux'da ham ochiladi.

- `src/catalog/`: manbalar va natijalarni tartiblash
- `src/install/`: yuklash, reja tuzish, Windows'da o'rnatish
- `src/i18n.rs`: til va tarjima makroslari
- `src/store.rs`: ilova holati va navbat
- `src/ui/`, `src/pages/`: ko'rinish
