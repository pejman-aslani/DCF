# DockForge روی ویندوز ۶۴ بیتی

DockForge اکنون علاوه بر لینوکس، روی **Windows 10/11 (x64)** هم اجرا می‌شود. رابط کاربری، تم‌ها، زبان‌ها (انگلیسی، فارسی RTL، گرجی)، آیکون‌های SVG، سینک سورس و همه امکانات مدیریت Docker مشترک‌اند.

## پیش‌نیازها

- **Docker Desktop** (با بک‌اند WSL 2 یا Hyper-V) یا Docker Engine روی ویندوز که کانال `\\.\pipe\docker_engine` را در اختیار بگذارد.
- برای Build از سورس: **Rust** (پایدار، Edition 2024) و **Visual Studio Build Tools** (بخش «Desktop development with C++»).
- برای قابلیت‌های Compose و DevTools: نصب `docker` CLI (معمولاً همراه Docker Desktop می‌آید) و در PATH بودن آن.
- برای تونل SSH: کلاینت `ssh` (OpenSSH برای ویندوز؛ در Windows 10/11 به‌صورت اختیاری نصب می‌شود).

## ساخت و اجرا

```powershell
# در ویندوز (MSVC x64)
cargo build --release --target x86_64-pc-windows-msvc

# خروجی:
# target\x86_64-pc-windows-msvc\release\dockforge.exe
```

یا در خود ویندوز بدون مشخص‌کردن target:

```powershell
cargo build --release
cargo run --release
```

### Cross-compile از لینوکس (GNU / MinGW-w64)

```bash
rustup target add x86_64-pc-windows-gnu
# نیازمند x86_64-w64-mingw32-gcc و بسته‌های mingw-w64 در PATH
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
  cargo build --release --target x86_64-pc-windows-gnu
```

### GitHub Actions

ورک‌فلو `.github/workflows/windows-build.yml` در هر push/PR و دستی (`workflow_dispatch`) فایل `DockForge-Windows-x64.zip` و `dockforge.exe` را می‌سازد و به‌عنوان artifact بارگذاری می‌کند.

## تفاوت‌های پلتفرمی (پورت‌شده)

| بخش | لینوکس | ویندوز ۶۴ بیتی |
| :--- | :--- | :--- |
| اتصال Docker محلی | Unix socket `/var/run/docker.sock` (و rootless) | Named pipe `//./pipe/docker_engine` (متغیر `DOCKER_HOST` با پیشوند `npipe://` هم پشتیبانی می‌شود) |
| `display_uri` میزبان محلی | `unix://...` | `npipe://...` |
| SSH tunnel | فوروارد به Unix socket موقت محلی | فوروارد به یک پورت TCP لوپ‌بک آزاد (`127.0.0.1`) و اتصال HTTP به آن |
| DevTools / Compose | `docker --host unix://...` | `docker --host npipe://...` (نیازمند docker CLI) |
| مانیتور منابع میزبان (CPU/رم/دیسک) | `/proc/stat`، `/proc/meminfo`، `df` | Win32 API (`GetSystemTimes`، `GlobalMemoryStatusEx`، `GetDiskFreeSpaceExW`) |
| بازکردن سرویس در مرورگر | `xdg-open` | `cmd /C start` (و در macOS `open`) |
| پنجره کنسول در حالت Release | — | مخفی (`windows_subsystem = "windows"`) |
| پوشه پشتیبان پیش‌فرض | `~/Downloads/DockForge` | `Downloads\DockForge` (از طریق `directories::UserDirs`) |

## نکات

- **کانتینرها و ایمیج‌ها**:
  Build از سورس (`Source Sync → Upgrade`) روی ماشین محلی که DockForge اجرا می‌شود انجام می‌گیرد؛ پس مسیر پروژه باید روی همان ماشین ویندوزی موجود باشد (مسیرهای `C:\...` یا `~/...` پشتیبانی می‌شوند).
- **Docker Desktop**: اگر Docker Desktop خاموش یا در حال راه‌اندازی باشد، اتصال اولیه با خطای ping مواجه می‌شود؛ پس از آماده‌شدن Docker Desktop دکمه Refresh یا اتصال مجدد را بزنید. گزینه Auto-reconnect در تنظیمات هر میزبان رعایت می‌شود.
- **فایل کانفیگ**: در ویندوز زیر پوشه Roaming کاربر (خروجی `ProjectDirs` برای `io.dockforge.dockforge`) ذخیره می‌شود و شامل میزبان‌ها، گروه‌ها، اتصال‌های سورس و تنظیمات است.
- **تونل SSH به سرور لینوکسی**: سوکت مقصد پیش‌فرض `/var/run/docker.sock` روی سرور ریموت است؛ در ویندوز، سمت کلاینت از پورت TCP محلی استفاده می‌شود و نیازی به Unix socket محلی نیست.
- **آیکون فایل اجرایی**: خروجی `dockforge.exe` فعلاً بدون آیکون سفارشی embedded است؛ افزودن `.ico` از طریق `winresource` در `build.rs` قابل انجام است.
