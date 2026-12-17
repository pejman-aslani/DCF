# DockForge — مستند جامع معماری و برنامه پیاده‌سازی

> **اپلیکیشن دسکتاپ مدیریت داکر با Rust خالص (`iced`) برای لینوکس (خروجی `.deb`) و ویندوز ۶۴ بیتی (خروجی `.exe`)** — جزئیات پورت ویندوز در `docs/WINDOWS.md`

---

## ۱. خلاصه پروژه و اهداف

**DockForge** یک ابزار دسکتاپ بومی، سریع و مدرن برای مدیریت کامل Docker روی لینوکس (Ubuntu / Debian) است که با زبان **Rust** و فریم‌ورک گرافیکی **`iced`** ساخته می‌شود.

### اهداف اصلی
- **اتصال انعطاف‌پذیر:** اتصال خودکار به داکر محلی (Unix Socket / Rootless) و اتصال به سرورهای ریموت از طریق `tcp://`، `https://` (TLS) و `ssh://user@host`.
- **رابط کاربری گرافیکی و مدرن:** طراحی تیره (Dark Slate) با کارت‌های گرافیکی، نمودارهای زنده (Sparklines & Gauges) و واکنش‌گرایی لحظه‌ای بدون نیاز به Node.js یا WebView.
- **مدیریت کامل کانتینرها:** Start، Stop، Restart، Pause/Unpause، Remove، **کلون (Clone)** و **بکاپ‌گیری/بازیابی (Backup & Restore)**.
- **مانیتورینگ و لاگ زنده:** نمایش آنی مصرف CPU، RAM، شبکه و دیسک به همراه استریم زنده لاگ‌ها با جستجو، فیلتر و رنگ‌بندی ANSI.
- **مدیریت وضعیت‌های اتوماتیک:** ویرایش زنده `Restart Policy`، مانیتورینگ `Healthcheck` و همگام‌سازی خودکار با استریم رویدادهای داکر (`/events`).
- **مدیریت کامل منابع:** پشتیبانی از **Images**، **Volumes**، **Networks** و **ترمینال تعاملی (`exec`)**.
- **بسته‌بندی استاندارد لینوکس:** خروجی تک‌فایل `.deb` با آیکون و فایل `.desktop` قابل نصب با `apt` / `dpkg`.

---

## ۲. پشته فناوری (Tech Stack)

| لایه | ابزار / Crate | نسخه پیشنهادی | کاربرد |
| :--- | :--- | :--- | :--- |
| زبان برنامه‌نویسی | Rust | `1.85+` (Edition 2024) | هسته اپلیکیشن و رابط کاربری |
| رابط کاربری (GUI) | `iced` (`tokio`, `canvas`, `svg`, `wgpu`) | `0.13` | رندر GPU-accelerated، معماری MVU، نمودارهای زنده با Canvas |
| کلاینت Docker API | `bollard` | `0.18` | ارتباط Async با Docker Engine (Socket, TCP, TLS, Streams) |
| زمان اجرا Async | `tokio` (`full`) | `1.x` | مدیریت استریم‌های همزمان (Events, Stats, Logs, Exec) |
| تونل ریموت SSH | `tokio::process` (`ssh`) | - | فوروارد امن سوکت داکر از سرور ریموت روی `ssh://` |
| آرشیو و فشرده‌سازی | `tar`, `flate2` | `0.4` / `1.x` | ساخت و استخراج فایل‌های بکاپ `.tar.gz` به صورت استریم |
| تنظیمات و پروفایل | `serde`, `toml`, `directories` | `1.x` / `0.8` / `6.x` | ذخیره پروفایل سرورها در `~/.config/dockforge/config.toml` |
| زمان و قالب‌بندی | `chrono`, `bytes`, `futures-util` | آخرین نسخه پایدار | تبدیل Timestamp لاگ‌ها و مدیریت بایت‌های استریم |
| بسته‌بندی `.deb` | `cargo-deb` | آخرین نسخه | تولید پکیج `.deb` با متادیتای `[package.metadata.deb]` |

---

## ۳. معماری سیستم

برنامه از الگوی **MVU (Model-View-Update)** در `iced` همراه با یک لایه سرویس غیرهمزمان (`DockerService`) پیروی می‌کند:

```mermaid
flowchart TB
    subgraph UI["لایه رابط کاربری (iced MVU)"]
        State["AppState\n(Active Host, Containers, Stats, Logs, Modals)"]
        View["Views & Canvas Charts\n(Sidebar, Dashboard, Grid/Table, Inspector)"]
        Sub["Subscriptions\n(Events, Stats, Logs, Exec, Reconnect Tick)"]
    end

    subgraph Core["لایه سرویس داکر (src/docker)"]
        Mgr["ConnectionManager\n(Local / TCP / TLS / SSH Tunnel)"]
        Ops["Container / Image / Volume / Network Ops"]
        Clone["Clone Engine"]
        Backup["Backup & Restore Engine"]
        Policy["Auto-State Engine\n(Restart Policy + Healthcheck)"]
    end

    subgraph Config["پیکربندی محلی"]
        Toml["~/.config/dockforge/config.toml"]
    end

    subgraph Targets["میزبان‌های Docker"]
        Local["unix:///var/run/docker.sock"]
        RemoteTLS["tcp:// | https:// (mTLS)"]
        RemoteSSH["ssh://user@host"]
    end

    State --> View
    Sub --> State
    State <--> Core
    Mgr <--> Toml
    Mgr --> Local
    Mgr --> RemoteTLS
    Mgr --> RemoteSSH
```

---

## ۴. جزئیات فنی ماژول‌ها

### ۴.۱ مدیریت اتصال (Local & Remote Hosts)
پروفایل هر سرور در `config.toml` با ساختار زیر ذخیره می‌شود:

```rust
pub struct HostProfile {
    pub id: String,
    pub name: String,              // مثلاً "Local Docker" یا "Production EU"
    pub endpoint: DockerEndpoint,
    pub auto_reconnect: bool,
}

pub enum DockerEndpoint {
    LocalSocket { path: PathBuf }, // پیش‌فرض: /var/run/docker.sock یا rootless
    Tcp { url: String },           // tcp://192.168.1.10:2375
    Tls {
        url: String,               // https://server.example.com:2376
        ca_path: PathBuf,
        cert_path: PathBuf,
        key_path: PathBuf,
    },
    Ssh {
        user: String,
        host: String,
        port: u16,                 // پیش‌فرض: 22
        identity_file: Option<PathBuf>,
        remote_socket: String,     // پیش‌فرض: /var/run/docker.sock
    },
}
```
- **مکانیزم SSH:** هنگام انتخاب پروفایل `Ssh`، یک سوکت محلی موقت در `/tmp/dockforge-ssh-<id>.sock` از طریق `ssh -N -L <local_sock>:<remote_socket> -p <port> user@host` ایجاد شده و `bollard` به آن متصل می‌شود. با بستن برنامه یا قطع اتصال، پروسه تونل و فایل سوکت به صورت خودکار پاک می‌شوند.
- **Auto-Reconnect:** در صورت قطع استریم `/events` یا خطای شبکه، وضعیت اتصال به `Reconnecting` تغییر کرده و با Backoff نمایی (2s, 4s, 8s, حداکثر 30s) مجدداً تلاش می‌شود.

### ۴.۲ وضعیت زنده و نمودارها (Live Events & Stats)
- **رویدادها (`docker.events()`):** شنود رویدادهای `start`, `stop`, `die`, `kill`, `pause`, `unpause`, `create`, `destroy`, `restart`, `health_status`, `update` جهت به‌روزرسانی آنی لیست کانتینرها بدون Polling.
- **آمار زنده (`docker.stats()`):** محاسبه دقیق:
  - `CPU % = (cpu_delta / system_cpu_delta) * online_cpus * 100.0`
  - `Memory Usage = usage - cache` و `Memory % = (used / limit) * 100.0`
  - `Network RX / TX` (نرخ بایت بر ثانیه) و `Block Read / Write`
- نگهداری تاریخچه ۶۰ نقطه آخر برای هر کانتینر (Ring Buffer) جهت رسم Sparkline و نمودار خطی زنده با `iced::widget::canvas`.

### ۴.۳ کلون کردن کانتینر (Clone Engine)
فرآیند کلون به شکل زیر عمل می‌کند:
1. فراخوانی `inspect_container(source_id)` برای خواندن کامل `Config`، `HostConfig` و `NetworkSettings`.
2. باز کردن مودال **Clone Container** با مقادیر پیش‌فرض:
   - نام پیشنهادی: `<original_name>-clone`
   - تشخیص خودکار پورت‌های Host اشغال‌شده و پیشنهاد پورت آزاد (یا امکان ویرایش دستی توسط کاربر).
   - انتخاب حالت کلون:
     - **Clean Clone:** ساخت کانتینر جدید از روی همان ایمیج و پیکربندی.
     - **Snapshot Clone:** ابتدا اجرای `commit_container` برای ثبت تغییرات فایل‌سیستم فعلی در یک ایمیج جدید، سپس ساخت کانتینر جدید از روی آن.
3. اجرای `create_container` و در صورت تیک زدن گزینه «اجرا بلافاصله»، اجرای `start_container`.

### ۴.۴ بکاپ‌گیری و بازیابی (Backup & Restore)
دو حالت بکاپ پشتیبانی می‌شود:
1. **بکاپ کامل (`<name>-<timestamp>.dockforge.tar.gz`):**
   - `metadata.json`: خروجی کامل `inspect_container` + نسخه فرمت بکاپ + تاریخ.
   - `image.tar`: خروجی `commit_container` و `export_image` (حفظ کامل وضعیت فایل‌سیستم کانتینر).
   - `volumes/<vol_name>.tar` (اختیاری): آرشیو کردن محتوای ولوم‌های متصل به کانتینر.
2. **خروجی سریع (`<name>-<timestamp>.tar`):**
   - استریم مستقیم `export_container` به دیسک.
- **بازیابی (Restore):** خواندن فایل `.dockforge.tar.gz`، ایمپورت ایمیج با `import_image`، بازگردانی ولوم‌ها در صورت وجود، و ساخت کانتینر با تنظیمات ذخیره شده در `metadata.json`.

### ۴.۵ مدیریت وضعیت‌های اتوماتیک (Restart Policy & Healthcheck)
- **Restart Policy:**
  - نمایش سیاست فعلی (`no`, `always`, `unless-stopped`, `on-failure`)، `MaximumRetryCount` و شمارنده `RestartCount`.
  - امکان تغییر زنده سیاست از طریق `update_container` بدون توقف یا ساخت مجدد کانتینر.
- **Healthcheck:**
  - نمایش وضعیت لحظه‌ای (`Healthy`, `Unhealthy`, `Starting`, `None`).
  - نمایش دستور تست (`Test`)، بازه (`Interval`)، مهلت (`Timeout`)، تعداد تلاش (`Retries`) و خروجی ۵ بررسی آخر (`Log`).
  - تشخیص خودکار وضعیت بحرانی (**Crash-Loop** یا **Unhealthy**) و نمایش نشانگر هشدار واضح روی کارت کانتینر و داشبورد.

### ۴.۶ لاگ‌های زنده (Live Logs)
- اتصال به `docker.logs()` با `stdout: true`, `stderr: true`, `follow: true`, `timestamps: true`.
- امکانات رابط کاربری لاگ:
  - پارس و نمایش رنگ‌های ANSI.
  - دکمه‌های `Follow / Pause`، `Clear`، `Timestamps On/Off`، فیلتر `All / stdout / stderr`.
  - انتخاب `Tail` (`100` / `500` / `2000` / `All`).
  - جستجوی لحظه‌ای با هایلایت متن.
  - خروجی گرفتن از لاگ‌ها در فایل `.log`.

### ۴.۷ مدیریت Images، Volumes، Networks و Exec Terminal
- **Images:** مشاهده لیست ایمیج‌ها، حجم، تگ و وضعیت استفاده؛ Pull ایمیج جدید با نوار پیشرفت؛ حذف و `Prune`؛ اجرای سریع کانتینر جدید از روی ایمیج.
- **Volumes:** لیست ولوم‌ها، Driver و Mountpoint؛ ساخت ولوم جدید؛ حذف و `Prune`؛ بکاپ گرفتن از ولوم.
- **Networks:** لیست شبکه‌ها، Driver، Subnet و کانتینرهای متصل؛ ساخت شبکه جدید؛ اتصال/قطع کانتینر به شبکه؛ حذف.
- **Exec Terminal:** ایجاد نشست با `create_exec` (`/bin/bash` با fallback به `/bin/sh`) و `start_exec`؛ نمایش خروجی زنده و کادر ورود دستور همراه با تاریخچه دستورات (کلیدهای بالا/پایین).

---

## ۵. طراحی رابط کاربری و پالت رنگی

| عنصر | کد رنگ پیشنهادی | کاربرد |
| :--- | :--- | :--- |
| پس‌زمینه اصلی (Canvas) | `#0D1117` | پس‌زمینه پنجره و فضای اصلی |
| سطح کارت‌ها (Surface) | `#161B22` | کارت کانتینرها، سایدبار، پنل‌ها |
| سطح ثانویه (Elevated) | `#1F2937` | مودال‌ها، هدر جدول، دکمه‌های Hover |
| حاشیه (Border) | `#30363D` | خطوط جداکننده ۱ پیکسلی |
| رنگ اصلی (Primary Accent) | `#38BDF8` (Cyan) | دکمه‌های اصلی، تب فعال، نمودار CPU |
| رنگ ثانویه (Secondary) | `#818CF8` (Indigo) | نمودار RAM، تگ‌ها |
| موفق / فعال (Running/Healthy) | `#34D399` (Emerald) | وضعیت کانتینر فعال و سالم |
| هشدار (Paused/Starting) | `#FBBF24` (Amber) | وضعیت متوقف موقت یا در حال ری‌استارت |
| خطا / بحرانی (Error/Unhealthy) | `#F87171` (Rose) | کانتینر Unhealthy، خطای اتصال، دکمه حذف |

---

## ۶. ساختار دایرکتوری پروژه

```text
docker-manager/
├── Cargo.toml                     # وابستگی‌ها + تنظیمات [package.metadata.deb]
├── docs/
│   └── PLAN.md                    # همین سند معماری و برنامه پیاده‌سازی
├── assets/
│   ├── dockforge.svg              # آیکون برداری اپلیکیشن
│   └── dockforge.desktop          # فایل لانچر دسکتاپ لینوکس
└── src/
    ├── main.rs                    # نقطه ورود و پیکربندی پنجره iced
    ├── app.rs                     # State اصلی، Message، update، view، subscription
    ├── theme.rs                   # پالت رنگی تیره و استایل‌های اختصاصی
    ├── config.rs                  # ذخیره و بارگذاری پروفایل‌های اتصال
    ├── docker/
    │   ├── mod.rs
    │   ├── client.rs              # مدیریت اتصال Local / TCP / TLS / SSH
    │   ├── ssh_tunnel.rs          # ساخت و مدیریت تونل SSH برای سرورهای ریموت
    │   ├── containers.rs          # عملیات کانتینرها + Restart Policy + Healthcheck
    │   ├── clone.rs               # منطق کلون کردن کانتینر و نگاشت پورت‌ها
    │   ├── backup.rs              # بکاپ کامل (.tar.gz) و بازیابی
    │   ├── events.rs              # استریم زنده رویدادهای داکر
    │   ├── stats.rs               # استریم زنده مصرف منابع (CPU/RAM/Net/IO)
    │   ├── logs.rs                # استریم زنده لاگ‌ها و پارس ANSI
    │   ├── exec.rs                # اجرای دستورات تعاملی داخل کانتینر
    │   ├── images.rs              # مدیریت ایمیج‌ها و Pull
    │   ├── volumes.rs             # مدیریت ولوم‌ها
    │   └── networks.rs            # مدیریت شبکه‌ها
    └── ui/
        ├── mod.rs
        ├── sidebar.rs             # سایدبار و سوئیچر سرورها
        ├── dashboard.rs           # داشبورد گرافیکی و خلاصه وضعیت سرور
        ├── containers.rs          # لیست و کارت‌های گرافیکی کانتینرها
        ├── container_detail.rs    # جزئیات کانتینر، Restart Policy و Healthcheck
        ├── charts.rs              # نمودارهای زنده با iced::widget::canvas
        ├── logs_view.rs           # نمایشگر لاگ زنده با جستجو و فیلتر
        ├── terminal_view.rs       # ترمینال exec داخل برنامه
        ├── images.rs              # صفحه ایمیج‌ها
        ├── volumes.rs             # صفحه ولوم‌ها
        ├── networks.rs            # صفحه شبکه‌ها
        └── modals/
            ├── mod.rs
            ├── connect.rs         # مودال افزودن/ویرایش اتصال داکر
            ├── clone.rs           # مودال کلون کانتینر
            ├── backup.rs          # مودال بکاپ و بازیابی
            └── policy.rs          # مودال ویرایش Restart Policy
```

---

## ۷. بسته‌بندی `.deb` با `cargo-deb`

تنظیمات بخش `[package.metadata.deb]` در `Cargo.toml`:
- **نام پکیج:** `dockforge`
- **مسیر باینری:** `/usr/bin/dockforge`
- **فایل دسکتاپ:** `/usr/share/applications/dockforge.desktop`
- **آیکون:** `/usr/share/icons/hicolor/scalable/apps/dockforge.svg`
- **وابستگی‌ها:** `$auto` (تشخیص خودکار کتابخانه‌های سیستم مثل `libc6`, `libxkbcommon0`, `libwayland-client0` و...)

دستور ساخت و نصب نهایی:
```bash
cargo deb
sudo apt install ./target/debian/dockforge_*.deb
```

---

## ۸. نقشه راه پیاده‌سازی (Roadmap)

- [ ] **فاز ۱ — اسکلت پروژه، تم و اتصال به داکر**
  - [ ] ساخت `Cargo.toml` و ساختار ماژول‌ها
  - [ ] پیاده‌سازی `theme.rs` و پنجره اصلی `iced`
  - [ ] پیاده‌سازی `config.rs` و `docker/client.rs` (Local, TCP, TLS, SSH Tunnel)
  - [ ] ساخت سایدبار، مودال اتصال و صفحه Dashboard اولیه
- [ ] **فاز ۲ — مدیریت کانتینرها، رویدادهای زنده و نمودارها**
  - [x] نمایش کارت‌های گرافیکی و حالت جدول با جستجو و فیلتر وضعیت
  - [x] اتصال به استریم `/events` برای آپدیت آنی بدون رفرش
  - [x] اتصال به استریم `/stats` و رسم نمودارهای زنده CPU / RAM / Net با `canvas`
  - [x] پیاده‌سازی عملیات `Start`, `Stop`, `Restart`, `Pause`, `Unpause`, `Remove`
  - [x] انتخاب چند کانتینر و اجرای گروهی Stop/Restart/Shutdown با مهلت ۳۰ ثانیه/Pause؛ خروجی چندتایی به `.tar.gz` و Import آرشیو پشتیبان
  - [x] میانبر مدیریت شبکه و تغییر پورت از مسیر Fast Swap کانتینر
- [x] **فاز ۳ — لاگ زنده، وضعیت‌های اتوماتیک، کلون و بکاپ**
  - [x] نمایشگر لاگ زنده با رنگ ANSI، جستجو، فیلتر، Auto-follow و ذخیره فایل
  - [x] پنل و مودال ویرایش `Restart Policy` و نمایش کامل `Healthcheck`
  - [x] موتور و مودال **Clone** (حالت Clean و Snapshot + نگاشت پورت‌ها)
  - [x] موتور و مودال **Backup & Restore** (`.tar.gz` کامل و `.tar` سریع)
- [x] **فاز ۴ — ایمیج‌ها، ولوم‌ها، شبکه‌ها (جامع) و ترمینال Exec**
  - [x] صفحه Images (لیست، Pull با پیشرفت، حذف، Prune، اجرا)
  - [x] صفحه Volumes (لیست، ساخت، حذف، Prune، بکاپ)
  - [x] صفحه Networks (مدیریت جامع و جنرال شبکه: پشتیبانی از درایورهای `bridge`, `overlay`, `macvlan`, `ipvlan`, `host`, `none`؛ تنظیم Subnet، Gateway، IP Range و IPv6؛ اتصال/قطع کانتینر با امکان تخصیص IP ثابت و Alias؛ نمایش گراف ارتباط کانتینرها در شبکه و تشخیص تداخل پورت)
  - [x] تب Exec Terminal داخل جزئیات کانتینر
- [x] **فاز ۵ — بسته‌بندی `.deb` و تست نهایی**
  - [x] طراحی `assets/dockforge.svg` و `assets/dockforge.desktop`
  - [x] نوشتن تست‌های واحد (`cargo test`) و بررسی بیلد Release
  - [x] تست عملی روی Docker محلی (اجرای کانتینر تست، کلون، بکاپ، لاگ، تغییر Policy)
  - [x] تولید و بررسی پکیج `.deb` با `cargo deb` و `dpkg-deb`

- [x] **فاز ۶ — کانتینرهای `PROGRAM`، بیلد از مسیر پروژه و به‌روزرسانی هوشمند**
  - [x] تعریف نوع کانتینر `PROGRAM` متصل به مسیر پروژه روی سیستم (`project_path`, `dockerfile_path`, `build_args`, `watch_mode`)
  - [x] ویزارد UI برای ساخت کانتینر از مسیر پروژه: تشخیص خودکار `Dockerfile` یا زبان پروژه (Rust, Node, Python, Go)، تنظیم پورت/ولوم/Env و بیلد مستقیم با نمایش لاگ بیلد
  - [x] به‌روزرسانی کانتینر از پروژه (Rebuild & Recreate با حفظ پیکربندی کانتینر، HostConfig و شبکه‌های متصل)

- [x] **فاز ۷ — کانفیگ بصری دیتابیس‌ها و وب‌سرویس‌ها + ارکستریتور کلون و جایگزینی سریع**
  - [x] فرم‌های آماده و بصری برای PostgreSQL, MySQL, MariaDB, Redis, MongoDB و وب‌سرویس‌های Nginx, Caddy و Traefik؛ ویرایش Image، نام، پورت، Env، Volume و فرمان
  - [x] کلون چندگانه با نگاشت پورت خودکار، Env/Volume سفارشی و گروه‌بندی
  - [x] Fast Swap با آماده‌سازی جایگزین، نگه‌داشتن پورت‌های فعلی و تلاش برای بازگرداندن کانتینر اصلی در صورت شکست
  - [x] شروع سریع سرویس‌های Asterisk، PostgreSQL و MySQL با پورت loopback و ساخت رمز تصادفی برای دیتابیس‌ها
  - [x] گروه‌بندی کانتینرها و ذخیره گروه‌ها برای هر میزبان
  - [x] نمایش راهنمای بازیابی کانتینرهای fail شده و دکمه تلاش مجدد
  - [x] Pull ایمیج از Docker Hub یا رجیستری سفارشی همراه با اعتبارنامه اختیاری
  - [x] نمایش فشرده و خوانای Labelهای ولوم
  - [x] مانیتور زنده CPU، RAM و فضای دیسک ریشه سیستم

- [x] **فاز ۸ — گزارش‌گیری پیشرفته از تغییرات کانتینرها (Audit & Change Reports)**
  - [x] ثبت ماندگار رویدادهای چرخه عمر و تشخیص تغییر Image، Env (با مخفی‌سازی مقدار)، پورت‌ها و Restart Policy
  - [x] نمایش تغییرات فایل‌سیستم کانتینر (`container diff`: فایل‌های اضافه‌شده، تغییریافته، حذف‌شده)
  - [x] خروجی گزارش در فرمت‌های `Markdown`، `JSON` و `CSV`

- [ ] **فاز ۹ — چندزبانه‌سازی (فارسی، گرجی، انگلیسی) و سیستم چندتمی (Multi-Theme)**
  - [ ] تکمیل ترجمه همه صفحه‌ها و پشتیبانی از چیدمان راست‌به‌چپ (RTL) برای فارسی (زیرساخت ترجمه و برچسب‌های اصلی آماده است)
  - [x] انتقال انتخاب زبان و تم به صفحه تنظیمات و قراردادن فونت Noto Sans Arabic همراه برنامه با شکل‌دهی پیشرفته برای نمایش حروف فارسی
  - [x] راست‌چین شدن ورودی‌ها و صفحه تنظیمات و انتقال سایدبار به سمت راست هنگام انتخاب فارسی
  - [x] پشتیبانی از تم‌های قابل تعویض در لحظه (Dark Slate، Nord، Tokyo Night، High-Contrast Light)
  - [x] ذخیره زبان و تم انتخابی در `config.toml`

- [x] **فاز ۱۰ — ابزارهای ویژه توسعه‌دهندگان (Dev Experience)**
  - [x] **Auto-Rebuild on File Change:** پایش پروژه‌های `PROGRAM` هر ۵ ثانیه و Rebuild/Replace خودکار هنگام تغییر فایل
  - [x] **مدیریت `.env` و پروفایل‌های محیطی:** Import/Export، ماسک مقادیر و پروفایل‌های Dev/Staging/Prod (پروفایل‌ها فقط در نشست جاری نگهداری می‌شوند)
  - [x] **Port Conflict Resolver:** بررسی اشغال پورت محلی، پیشنهاد پورت آزاد و میانبر بازکردن در مرورگر
  - [x] **Docker Compose:** اجرای Up/Down/Status/Recent logs با Docker CLI روی مسیر پروژه
  - [x] **Smart Disk Cleaner:** گزارش مصرف Docker و پاک‌سازی ایمیج‌های dangling، ولوم‌های استفاده‌نشده و build cache
