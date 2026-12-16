use crate::config::Language;
use std::sync::atomic::{AtomicU8,Ordering};

static LANGUAGE:AtomicU8=AtomicU8::new(0);
pub fn set_language(language:Language){LANGUAGE.store(match language{Language::English=>0,Language::Persian=>1,Language::Georgian=>2},Ordering::Relaxed);}
pub fn current()->Language{match LANGUAGE.load(Ordering::Relaxed){1=>Language::Persian,2=>Language::Georgian,_=>Language::English}}
pub fn is_rtl()->bool{current()==Language::Persian}
pub fn translate(value:&str)->String{
    let language=current(); if language==Language::English{return value.into();}
    let (fa,ka)=match value {
        "Dashboard"=>("داشبورد","მთავარი პანელი"),"Containers"=>("کانتینرها","კონტეინერები"),"Images"=>("ایمیج‌ها","იმიჯები"),"Volumes"=>("ولوم‌ها","ტომები"),"Networks"=>("شبکه‌ها","ქსელები"),"Projects"=>("پروژه‌ها","პროექტები"),"Audit & Changes"=>("ممیزی و تغییرات","აუდიტი და ცვლილებები"),
        "Settings"=>("تنظیمات","პარამეტრები"),"Language & typography"=>("زبان و نوشتار","ენა და ტიპოგრაფია"),"Choose the interface language. Persian uses the bundled Noto Sans Arabic font for complete glyph coverage."=>("زبان رابط را انتخاب کنید. برای نمایش کامل حروف فارسی، فونت Noto Sans Arabic همراه برنامه بارگذاری می‌شود.","აირჩიეთ ინტერფეისის ენა."),"Current language"=>("زبان فعلی","მიმდინარე ენა"),"Appearance"=>("ظاهر برنامه","გარეგნობა"),"Switch the color theme without restarting the application."=>("رنگ‌بندی را بدون راه‌اندازی دوباره برنامه تغییر دهید.","შეცვალეთ ფერები პროგრამის გადატვირთვის გარეშე."),"Change language"=>("تغییر زبان","ენის შეცვლა"),"Change theme"=>("تغییر پوسته","თემის შეცვლა"),"Current theme"=>("پوسته فعلی","მიმდინარე თემა"),
        "Connected"=>("متصل","დაკავშირებულია"),"Connecting..."=>("در حال اتصال...","დაკავშირება..."),"Refresh"=>("تازه‌سازی","განახლება"),"Start"=>("شروع","გაშვება"),"Stop"=>("توقف","გაჩერება"),"Restart"=>("راه‌اندازی مجدد","გადატვირთვა"),"Pause"=>("مکث","შეჩერება"),"Resume"=>("ادامه","გაგრძელება"),"Remove"=>("حذف","წაშლა"),"Details"=>("جزئیات","დეტალები"),"Logs"=>("لاگ‌ها","ლოგები"),"Clone"=>("کلون","კლონი"),"Backup"=>("پشتیبان‌گیری","სარეზერვო ასლი"),"Search name, image, id…"=>("جستجوی نام، ایمیج یا شناسه…","სახელის, იმიჯის ან ID-ის ძიება…"),
        "All"=> ("همه","ყველა"), "Running"=> ("در حال اجرا","მუშაობს"), "Paused"=> ("متوقف موقت","შეჩერებულია"), "Stopped"=> ("متوقف","გაჩერებულია"), "Cards"=> ("کارت‌ها","ბარათები"), "Table"=> ("جدول","ცხრილი"), "Name"=> ("نام","სახელი"), "State"=> ("وضعیت","სტატუსი"), "Image"=> ("ایمیج","იმიჯი"), "Sort:"=> ("مرتب‌سازی:","დალაგება:"), "Deselect visible"=> ("لغو انتخاب موارد نمایش‌داده‌شده","მონიშნულის მოხსნა"), "Select visible"=> ("انتخاب موارد نمایش‌داده‌شده","ყველას მონიშვნა"), "Grouped"=> ("گروه‌بندی‌شده","დაჯგუფებულია"), "Group by family"=> ("گروه‌بندی بر اساس خانواده","ოჯახის მიხედვით დაჯგუფება"), "GROUP"=> ("گروه","ჯგუფი"), "Save group"=> ("ذخیره گروه","ჯგუფის შენახვა"), "SUGGESTED RECOVERY"=> ("پیشنهاد بازیابی","აღდგენის რჩევა"), "View logs"=> ("مشاهده گزارش‌ها","ლოგების ნახვა"), "Shutdown (30s)"=> ("خاموش‌سازی (۳۰ ثانیه)","გამორთვა (30 წმ)"), "Export selected .tar.gz"=> ("خروجی موارد انتخاب‌شده .tar.gz","მონიშნულის ექსპორტი .tar.gz"), "Import archive"=> ("درون‌ریزی آرشیو","არქივის იმპორტი"), "Backup archive path (.dockforge.tar.gz)"=> ("مسیر آرشیو پشتیبان (.dockforge.tar.gz)","არქივის მისამართი"), "family / service group"=> ("خانواده / گروه سرویس","ოჯახი / სერვისის ჯგუფი"),
        "Markdown"=> ("Markdown","Markdown"), "JSON"=> ("JSON","JSON"), "CSV"=> ("CSV","CSV"), "FILESYSTEM DIFF"=> ("تغییرات فایل‌سیستم","ფაილური სისტემის ცვლილებები"), "Loading Docker container diff…"=> ("در حال دریافت تغییرات کانتینر…","კონტეინერის ცვლილებების ჩატვირთვა…"), "Choose a container below to inspect added, changed, and deleted paths."=> ("برای دیدن مسیرهای افزوده، تغییرکرده و حذف‌شده، کانتینری از فهرست زیر انتخاب کنید.","აირჩიეთ კონტეინერი ცვლილებების სანახავად."), "INSPECT A CONTAINER"=> ("بررسی یک کانتینر","კონტეინერის შემოწმება"), "No containers available on this host."=> ("کانتینری روی این میزبان وجود ندارد.","ამ ჰოსტზე კონტეინერები არ არის."), "Filesystem diff"=> ("تغییرات فایل‌سیستم","ფაილური სისტემის ცვლილებები"), "CHANGE HISTORY"=> ("تاریخچه تغییرات","ცვლილებების ისტორია"), "Loading audit history…"=> ("در حال بارگذاری تاریخچه ممیزی…","აუდიტის ისტორიის ჩატვირთვა…"), "No changes recorded yet. DockForge records lifecycle events and configuration changes while connected."=> ("هنوز تغییری ثبت نشده است. DockForge هنگام اتصال، رویدادهای چرخه عمر و تغییرات پیکربندی را ثبت می‌کند.","ცვლილებები ჯერ არ არის."),
        "Open Containers"=> ("رفتن به کانتینرها","კონტეინერების გახსნა"), "Connection Failed"=> ("اتصال ناموفق بود","კავშირი ვერ დამყარდა"), "Retry Connection"=> ("تلاش دوباره برای اتصال","ხელახლა დაკავშირება"), "Add / Switch Host"=> ("افزودن / تغییر میزبان","ჰოსტის დამატება / შეცვლა"), "Connecting to Docker Engine..."=> ("در حال اتصال به موتور Docker...","Docker Engine-თან დაკავშირება..."), "CONTAINERS NEED ATTENTION"=> ("کانتینرهای نیازمند توجه","კონტეინერებს ყურადღება სჭირდება"), "Inspect containers"=> ("بررسی کانتینرها","კონტეინერების შემოწმება"), "DOCKER ENGINE DETAILS"=> ("جزئیات موتور Docker","Docker Engine-ის დეტალები"), "Engine Name"=> ("نام موتور","ძრავის სახელი"), "Version"=> ("نسخه","ვერსია"), "Operating System"=> ("سیستم‌عامل","ოპერაციული სისტემა"), "Architecture"=> ("معماری","არქიტექტურა"), "HOST HARDWARE & DISK"=> ("سخت‌افزار میزبان و دیسک","ჰოსტის აპარატურა და დისკი"), "Reading host CPU, memory, and disk…"=> ("در حال خواندن پردازنده، حافظه و دیسک میزبان…","ჰოსტის CPU-ის, მეხსიერებისა და დისკის წაკითხვა…"), "Waiting for Docker Engine data..."=> ("در انتظار اطلاعات موتور Docker...","Docker Engine-ის მონაცემების მოლოდინი..."),
        "Developer tools"=> ("ابزارهای توسعه‌دهنده","დეველოპერის ხელსაწყოები"),"Developer Tools"=> ("ابزارهای توسعه‌دهنده","დეველოპერის ხელსაწყოები"), "Environment files, Compose stacks, and Docker disk cleanup"=> ("مدیریت فایل‌های محیطی، پشته‌های Compose و پاک‌سازی دیسک Docker","გარემოს ფაილები, Compose სტეკები და დისკის გასუფთავება"), "Inspect disk"=> ("بررسی دیسک","დისკის შემოწმება"), "Save profile"=> ("ذخیره پروفایل","პროფილის შენახვა"), "ENVIRONMENT PROFILES (.env)"=> ("پروفایل‌های محیطی (.env)","გარემოს პროფილები (.env)"), "DOCKER COMPOSE STACK"=> ("پشته Docker Compose","Docker Compose სტეკი"), "SMART DISK CLEANER"=> ("پاک‌سازی هوشمند دیسک","დისკის ჭკვიანი გასუფთავება"), "Review Docker image, container, volume, and build-cache usage before pruning unused resources."=> ("پیش از پاک‌سازی منابع بلااستفاده، مصرف ایمیج‌ها، کانتینرها، ولوم‌ها و حافظه ساخت Docker را بررسی کنید.","გასუფთავებამდე შეამოწმეთ Docker-ის რესურსების გამოყენება."), "Prune unused Docker resources"=> ("پاک‌سازی منابع بلااستفاده Docker","გამოუყენებელი Docker რესურსების გასუფთავება"), "Profile name"=> ("نام پروفایل","პროფილის სახელი"), "KEY=VALUE pairs separated by commas"=> ("متغیرها با قالب KEY=VALUE و جداشده با ویرگول","KEY=VALUE მნიშვნელობები მძიმით"), ".env file path"=> ("مسیر فایل .env",".env ფაილის მისამართი"), "Project directory containing compose.yaml"=> ("مسیر پروژه شامل compose.yaml","პროექტის საქაღალდე compose.yaml-ით"),
        "Pulling…"=> ("در حال دریافت…","ჩამოტვირთვა…"), "Pull"=> ("دریافت","ჩამოტვირთვა"), "Prune"=> ("پاک‌سازی","გასუფთავება"), "DOCKER HUB / CUSTOM REGISTRY"=> ("Docker Hub / رجیستری سفارشی","Docker Hub / მორგებული რეესტრი"), "Use redis:7 for Docker Hub, or registry.example.com/team/image:tag for a custom registry. Credentials are sent with this pull and are not saved."=> ("برای Docker Hub از redis:7 و برای رجیستری سفارشی از registry.example.com/team/image:tag استفاده کنید. اطلاعات ورود فقط برای این دریافت فرستاده می‌شود و ذخیره نمی‌شود.","გამოიყენეთ Docker Hub ან მორგებული რეესტრი."), "SERVICE TEMPLATES"=> ("قالب سرویس‌ها","სერვისის შაბლონები"), "Database presets use persistent named volumes and generate passwords when left blank. Published ports bind to loopback. Traefik Docker discovery requires adding the Docker socket mount explicitly."=> ("قالب‌های پایگاه‌داده از ولوم‌های پایدار استفاده می‌کنند و برای رمز خالی، رمز می‌سازند. پورت‌های منتشرشده فقط روی loopback قرار می‌گیرند. برای شناسایی Docker در Traefik باید سوکت Docker را به‌صورت mount اضافه کنید.","მონაცემთა ბაზის შაბლონები იყენებს მუდმივ ტომებს."), "Suggest port"=> ("پیشنهاد پورت","პორტის შეთავაზება"), "Open in browser"=> ("بازکردن در مرورگر","ბრაუზერში გახსნა"), "Template selected: "=> ("قالب انتخاب‌شده: ","არჩეული შაბლონი: "), "Build and launch"=> ("ساخت و اجرا","შექმნა და გაშვება"), "Loading images…"=> ("در حال بارگذاری ایمیج‌ها…","იმიჯების ჩატვირთვა…"), "No images found on this host."=> ("ایمیجی روی این میزبان پیدا نشد.","ამ ჰოსტზე იმიჯები ვერ მოიძებნა."), "Run"=> ("اجرا","გაშვება"), "Pull image (e.g. nginx:latest)…"=> ("نام ایمیج برای دریافت (مثلاً nginx:latest)…","იმიჯის ჩამოტვირთვა (მაგ. nginx:latest)…"), "Registry host (optional)"=> ("میزبان رجیستری (اختیاری)","რეესტრის ჰოსტი (არასავალდებულო)"), "Username (optional)"=> ("نام کاربری (اختیاری)","მომხმარებელი (არასავალდებულო)"), "Password / token (optional)"=> ("رمز / توکن (اختیاری)","პაროლი / ტოკენი (არასავალდებულო)"), "Container name"=> ("نام کانتینر","კონტეინერის სახელი"), "Host port"=> ("پورت میزبان","ჰოსტის პორტი"), "Environment KEY=VALUE, comma separated"=> ("متغیرهای محیطی KEY=VALUE، جداشده با ویرگول","გარემო KEY=VALUE, მძიმით"), "Volumes host:container (Traefik needs Docker socket)"=> ("ولوم‌ها با قالب میزبان:کانتینر (Traefik به سوکت Docker نیاز دارد)","ტომები host:container"), "Command arguments, comma separated (Traefik template is preconfigured)"=> ("آرگومان‌های فرمان، جداشده با ویرگول (قالب Traefik از پیش تنظیم شده است)","ბრძანების არგუმენტები, მძიმით"),
        "Backup & restore"=> ("پشتیبان‌گیری و بازیابی","სარეზერვო ასლი და აღდგენა"), "Close"=> ("بستن","დახურვა"), "CREATE BACKUP"=> ("ایجاد نسخه پشتیبان","სარეზერვო ასლის შექმნა"), "DESTINATION DIRECTORY"=> ("پوشه مقصد","დანიშნულების საქაღალდე"), "Creating backup…"=> ("در حال ساخت نسخه پشتیبان…","სარეზერვო ასლის შექმნა…"), "Create backup"=> ("ساخت نسخه پشتیبان","სარეზერვო ასლის შექმნა"), "RESTORE"=> ("بازیابی","აღდგენა"), "Restoring…"=> ("در حال بازیابی…","აღდგენა…"), "Restore archive"=> ("بازیابی آرشیو","არქივის აღდგენა"), "/path/to/backup"=> ("/مسیر/نسخه-پشتیبان","/გზა/სარეზერვო-ასლამდე"), "/path/to/backup.dockforge.tar.gz"=> ("/مسیر/نسخه.dockforge.tar.gz","/გზა/backup.dockforge.tar.gz"),
        "Clone container"=> ("کلون کانتینر","კონტეინერის კლონი"), "Reading container configuration…"=> ("در حال خواندن پیکربندی کانتینر…","კონტეინერის კონფიგურაციის წაკითხვა…"), "NEW NAME"=> ("نام جدید","ახალი სახელი"), "CLONES"=> ("تعداد کلون‌ها","კლონების რაოდენობა"), "FAMILY / GROUP"=> ("خانواده / گروه","ოჯახი / ჯგუფი"), "ENVIRONMENT OVERRIDES (KEY=VALUE)"=> ("بازنویسی متغیرهای محیطی (KEY=VALUE)","გარემოს ცვლადების ჩანაცვლება (KEY=VALUE)"), "ADDITIONAL VOLUME MOUNTS (host:container)"=> ("اتصال ولوم‌های اضافه (میزبان:کانتینر)","დამატებითი ტომების მიბმა (host:container)"), "SOURCE IMAGE"=> ("ایمیج مبدا","წყარო იმიჯი"), "SOURCE STATE"=> ("وضعیت مبدا","წყაროს სტატუსი"), "MODE"=> ("حالت","რეჟიმი"), "host port"=> ("پورت میزبان","ჰოსტის პორტი"), "HOST PORT MAPPING"=> ("نگاشت پورت میزبان","ჰოსტის პორტის მიბმა"), "Cancel"=> ("لغو","გაუქმება"), "Creating clone…"=> ("در حال ساخت کلون…","კლონის შექმნა…"), "Create clone"=> ("ساخت کلون","კლონის შექმნა"), "container-clone"=> ("container-clone","container-clone"), "optional"=> ("اختیاری","არასავალდებულო"), "KEY=value, OTHER=value"=> ("KEY=value, OTHER=value","KEY=value, OTHER=value"), "/host/path:/container/path"=> ("/مسیر/میزبان:/مسیر/کانتینر","/host/path:/container/path"), "auto"=> ("خودکار","ავტომატური"),
        "Remove container"=> ("حذف کانتینر","კონტეინერის წაშლა"), "Images, volumes and networks are not affected."=> ("ایمیج‌ها، ولوم‌ها و شبکه‌ها تغییری نمی‌کنند.","იმიჯები, ტომები და ქსელები არ შეიცვლება."), "Display Name"=> ("نام نمایشی","საჩვენებელი სახელი"), "Unix Socket Path"=> ("مسیر سوکت Unix","Unix სოკეტის მისამართი"), "Docker TCP URL"=> ("نشانی TCP داکر","Docker TCP მისამართი"), "Docker HTTPS URL"=> ("نشانی HTTPS داکر","Docker HTTPS მისამართი"), "CA Certificate (ca.pem)"=> ("گواهی CA (ca.pem)","CA სერტიფიკატი (ca.pem)"), "Client Certificate (cert.pem)"=> ("گواهی کارخواه (cert.pem)","კლიენტის სერტიფიკატი (cert.pem)"), "Client Key (key.pem)"=> ("کلید کارخواه (key.pem)","კლიენტის გასაღები (key.pem)"), "SSH User"=> ("کاربر SSH","SSH მომხმარებელი"), "Host / IP"=> ("میزبان / IP","ჰოსტი / IP"), "Port"=> ("پورت","პორტი"), "Identity File (optional, e.g. ~/.ssh/id_ed25519)"=> ("فایل هویت (اختیاری، مانند ~/.ssh/id_ed25519)","იდენტობის ფაილი (არასავალდებულო)"), "Remote Docker Socket"=> ("سوکت Docker راه‌دور","დისტანციური Docker სოკეტი"), "Add Docker Host"=> ("افزودن میزبان Docker","Docker ჰოსტის დამატება"), "Save & Connect"=> ("ذخیره و اتصال","შენახვა და დაკავშირება"), "e.g. Production Server"=> ("مثلاً سرور عملیاتی","მაგ. Production სერვერი"), "tcp://192.168.1.50:2375"=> ("tcp://192.168.1.50:2375","tcp://192.168.1.50:2375"), "https://docker.example.com:2376"=> ("https://docker.example.com:2376","https://docker.example.com:2376"), "root"=> ("root","root"), "Leave empty for ssh-agent / default key"=> ("برای استفاده از ssh-agent یا کلید پیش‌فرض خالی بگذارید","დატოვეთ ცარიელი ssh-agent-ისთვის"),
        "Live logs"=> ("گزارش زنده","ცოცხალი ლოგები"), "Inspecting container…"=> ("در حال بررسی کانتینر…","კონტეინერის შემოწმება…"), "Running…"=> ("در حال اجرا…","მუშაობს…"), "Max retries"=> ("حداکثر تلاش مجدد","მაქსიმალური ცდები"), "Applying…"=> ("در حال اعمال…","გამოყენება…"), "Apply policy"=> ("اعمال سیاست","პოლიტიკის გამოყენება"), "CRASH LOOP / UNHEALTHY"=> ("چرخه خرابی / ناسالم","ავარიული ციკლი / არაჯანსაღი"), "Inspect the live logs and healthcheck output below before restarting."=> ("پیش از راه‌اندازی دوباره، گزارش زنده و خروجی بررسی سلامت را ببینید.","გადატვირთვამდე შეამოწმეთ ლოგები და ჯანმრთელობის შემოწმება."), "Command (e.g. ls -la)…"=> ("فرمان (مثلاً ls -la)…","ბრძანება (მაგ. ls -la)…"), "Clear"=> ("پاک‌کردن","გასუფთავება"), "Export .log"=> ("خروجی .log","ექსპორტი .log"), "TAIL"=> ("تعداد خطوط پایانی","ბოლო ხაზები"), "STREAM"=> ("جریان","ნაკადი"), "Search logs…"=> ("جستجو در گزارش‌ها…","ლოგების ძიება…"),
        "PORT CONFLICTS DETECTED"=> ("تداخل پورت شناسایی شد","პორტის კონფლიქტი აღმოჩენილია"), "CONTAINER CONNECTION GRAPH"=> ("نمودار ارتباط کانتینرها","კონტეინერების კავშირის გრაფი"), "Containers that share one or more networks can reach each other directly."=> ("کانتینرهای متصل به یک شبکه می‌توانند مستقیماً با هم ارتباط بگیرند.","საერთო ქსელში მყოფ კონტეინერებს პირდაპირი კავშირი შეუძლიათ."), "Loading networks…"=> ("در حال بارگذاری شبکه‌ها…","ქსელების ჩატვირთვა…"), "No networks found on this host."=> ("شبکه‌ای روی این میزبان پیدا نشد.","ამ ჰოსტზე ქსელები ვერ მოიძებნა."), "CREATE NETWORK"=> ("ایجاد شبکه","ქსელის შექმნა"), "DRIVER"=> ("درایور","დრაივერი"), "Creating…"=> ("در حال ایجاد…","შექმნა…"), "Built-in"=> ("داخلی","ჩაშენებული"), "No containers connected."=> ("کانتینری متصل نیست.","კონტეინერები დაკავშირებული არ არის."), "Disconnect"=> ("قطع اتصال","გათიშვა"), "CONNECT CONTAINER"=> ("اتصال کانتینر","კონტეინერის დაკავშირება"), "Connect"=> ("اتصال","დაკავშირება"), "Name…"=> ("نام…","სახელი…"), "Subnet (e.g. 172.28.0.0/16)"=> ("زیرشبکه (مثلاً 172.28.0.0/16)","ქვექსელი (მაგ. 172.28.0.0/16)"), "Gateway"=> ("دروازه شبکه","კარიბჭე"), "IP range"=> ("بازه IP","IP დიაპაზონი"), "Container name or ID…"=> ("نام یا شناسه کانتینر…","კონტეინერის სახელი ან ID…"), "Static IPv4 (optional)"=> ("IPv4 ثابت (اختیاری)","სტატიკური IPv4 (არასავალდებულო)"), "Aliases (comma separated)"=> ("نام‌های مستعار، جداشده با ویرگول","ფსევდონიმები, მძიმით"),
        "Build from project"=> ("ساخت از پروژه","პროექტიდან აწყობა"), "Create a PROGRAM container from a local project directory."=> ("ساخت کانتینر PROGRAM از پوشه پروژه روی این دستگاه.","PROGRAM კონტეინერის შექმნა ლოკალური პროექტიდან."), "Build & Run"=> ("ساخت و اجرا","აწყობა და გაშვება"), "Detect project"=> ("تشخیص پروژه","პროექტის ამოცნობა"), "Rebuilds the PROGRAM container when source files change (checks every 5 seconds)."=> ("با تغییر فایل‌های منبع، کانتینر PROGRAM دوباره ساخته می‌شود (بررسی هر ۵ ثانیه).","წყაროს ფაილების ცვლილებისას PROGRAM ხელახლა აიწყობა."), "BUILD OUTPUT"=> ("خروجی ساخت","აწყობის შედეგი"), "Build logs will appear here."=> ("گزارش ساخت اینجا نمایش داده می‌شود.","აწყობის ლოგები აქ გამოჩნდება."), "EXISTING PROGRAM CONTAINERS"=> ("کانتینرهای PROGRAM موجود","არსებული PROGRAM კონტეინერები"), "No PROGRAM containers found on this host."=> ("کانتینر PROGRAM روی این میزبان پیدا نشد.","ამ ჰოსტზე PROGRAM კონტეინერები ვერ მოიძებნა."), "Load for rebuild"=> ("بارگذاری برای ساخت مجدد","ხელახლა ასაწყობად ჩატვირთვა"),
        "DockForge"=> ("داک‌فورج","DockForge"), "Docker Manager"=> ("مدیریت Docker","Docker მენეჯერი"), "HOSTS"=> ("میزبان‌ها","ჰოსტები"), "+ Add"=> ("+ افزودن","+ დამატება"), "ENGINE SUMMARY"=> ("خلاصه موتور","ძრავის შეჯამება"), "CPUs / RAM"=> ("پردازنده / حافظه","CPU / RAM"), "No engine data"=> ("اطلاعاتی از موتور در دسترس نیست","ძრავის მონაცემები არ არის"), "WORKSPACE"=> ("محیط کار","სამუშაო სივრცე"),
        "NEW VOLUME"=> ("ولوم جدید","ახალი ტომი"), "Loading volumes…"=> ("در حال بارگذاری ولوم‌ها…","ტომების ჩატვირთვა…"), "No volumes found on this host."=> ("ولومی روی این میزبان پیدا نشد.","ამ ჰოსტზე ტომები ვერ მოიძებნა."), "no labels"=> ("بدون برچسب","იარლიყების გარეშე"), "Volume name…"=> ("نام ولوم…","ტომის სახელი…"), "Driver (default: local)"=> ("درایور (پیش‌فرض: local)","დრაივერი (ნაგულისხმევი: local)"),
        // ---- Container workspace -------------------------------------------------
        "Manage container lifecycle, resources and recovery."=> ("مدیریت چرخه عمر، منابع و بازیابی کانتینرها.","კონტეინერების სასიცოცხლო ციკლის, რესურსებისა და აღდგენის მართვა."),
        "total"=> ("کل","სულ"), "unhealthy"=> ("ناسالم","არაჯანსაღი"), "selected"=> ("انتخاب‌شده","არჩეული"),
        "Search containers, images, ports…"=> ("جستجوی کانتینر، ایمیج یا پورت…","კონტეინერების, იმიჯებისა და პორტების ძიება…"),
        "Sort"=> ("مرتب‌سازی","დალაგება"), "Group"=> ("گروه","ჯგუფი"),
        "Clear selection"=> ("لغو انتخاب","არჩევის გასუფთავება"), "Dismiss"=> ("بستن","დახურვა"),
        "Import archive path"=> ("مسیر آرشیو برای درون‌ریزی","არქივის იმპორტის მისამართი"),
        "Import backup archive"=> ("درون‌ریزی آرشیو پشتیبان","სარეზერვო არქივის იმპორტი"),
        "Export selected"=> ("خروجی موارد انتخاب‌شده","არჩეულის ექსპორტი"),
        "No containers yet"=> ("هنوز کانتینری وجود ندارد","კონტეინერები ჯერ არ არის"),
        "This Docker engine has no containers yet. Pull an image and run your first container."=> ("این موتور Docker هنوز کانتینری ندارد. یک ایمیج دریافت کنید و اولین کانتینر را اجرا کنید.","ამ Docker ძრავას ჯერ კონტეინერები არ აქვს."),
        "No containers match the current search and filter."=> ("هیچ کانتینری با جستجو و فیلتر فعلی مطابقت ندارد.","არც ერთი კონტეინერი არ ემთხვევა ძიებას."),
        "Fetching containers from the Docker engine…"=> ("در حال دریافت کانتینرها از موتور Docker…","კონტეინერების მიღება Docker-იდან…"),
        "Try Start"=> ("تلاش برای اجرا","გაშვების ცდა"), "Try Restart"=> ("تلاش برای راه‌اندازی مجدد","გადატვირთვის ცდა"),
 "no published ports"=> ("پورت منتشرشده ندارد","გამოქვეყნებული პორტი არ არის"),
        "Change ports"=> ("تغییر پورت‌ها","პორტების შეცვლა"), "Ports"=> ("پورت‌ها","პორტები"),
        "CRASH LOOP"=> ("چرخه خرابی","ავარიული ციკლი"), "Healthy"=> ("سالم","ჯანმრთელი"),
        "Unhealthy"=> ("ناسالم","არაჯანსაღი"), "Starting"=> ("در حال شروع","იწყება"),
        "Show import"=> ("نمایش درون‌ریزی","იმპორტის ჩვენება"), "Hide import"=> ("بستن درون‌ریزی","იმპორტის დამალვა"),
        // ---- Container detail ----------------------------------------------------
        "Overview"=> ("نمای کلی","მიმოხილვა"), "Exec Terminal"=> ("ترمینال اجرا","ტერმინალი"),
 "Press Enter to run  •  ↑/↓ command history"=> ("برای اجرا Enter بزنید  •  تاریخچه با ↑/↓","Enter — გაშვება  •  ↑/↓ ისტორია"),
        "last exit"=> ("آخرین خروج","ბოლო გასვლა"), "No published ports."=> ("پورت منتشرشده‌ای وجود ندارد.","გამოქვეყნებული პორტები არ არის."),
        "No mounts."=> ("اتصالی وجود ندارد.","მიბმები არ არის."), "No environment variables."=> ("متغیر محیطی وجود ندارد.","გარემოს ცვლადები არ არის."),
        "RESTART POLICY"=> ("سیاست راه‌اندازی مجدد","გადატვირთვის პოლიტიკა"),
 "Restart count"=> ("تعداد راه‌اندازی مجدد","გადატვირთვების რაოდენობა"),
        "Max retry count"=> ("حداکثر تلاش مجدد","მაქს. ცდების რაოდენობა"), "HEALTHCHECK"=> ("بررسی سلامت","ჯანმრთელობის შემოწმება"),
        "No healthcheck configured for this container."=> ("برای این کانتینر بررسی سلامتی تنظیم نشده است.","ამ კონტეინერს ჯანმრთელობის შემოწმება არ აქვს."),
        "Interval"=> ("بازه","ინტერვალი"), "Timeout"=> ("مهلت","დროის ლიმიტი"), "Start period"=> ("دوره شروع","საწყისი პერიოდი"),
        "Retries"=> ("تلاش‌ها","ცდები"), "Failing streak"=> ("توالی خطا","წარუმატებლობის სერია"),
        "No probe results yet."=> ("هنوز نتیجه‌ای از بررسی نیست.","შემოწმების შედეგები ჯერ არ არის."),
        "OVERVIEW"=> ("نمای کلی","მიმოხილვა"), "PORTS"=> ("پورت‌ها","პორტები"), "MOUNTS"=> ("اتصالات","მიბმები"),
        "ENVIRONMENT"=> ("متغیرهای محیطی","გარემო"), "Container ID"=> ("شناسه کانتینر","კონტეინერის ID"),
        "Exit code"=> ("کد خروج","გასვლის კოდი"), "Started at"=> ("زمان شروع","დაწყების დრო"),
        "Command"=> ("فرمان","ბრძანება"), "Network"=> ("شبکه","ქსელი"), "PID"=> ("PID","PID"),
        "Probe history"=> ("تاریخچه بررسی","შემოწმების ისტორია"), "No probes"=> ("بررسی‌ای نیست","შემოწმებები არ არის"),
        // ---- Logs ----------------------------------------------------------------
        "lines buffered"=> ("خط در حافظه","ხაზი ბუფერში"), "stream ended"=> ("پایان جریان","ნაკადი დასრულდა"),
        "paused — new output is discarded"=> ("متوقف — خروجی جدید ذخیره نمی‌شود","შეჩერებულია — ახალი გამომავალი იკარგება"),
        "following"=> ("در حال دنبال‌کردن","მიჰყვება"), "Follow"=> ("دنبال‌کردن","მიჰყვება"),
        "Timestamps: on"=> ("زمان‌ها: روشن","დროები: ჩართული"), "Timestamps: off"=> ("زمان‌ها: خاموش","დროები: გამორთული"),
 "No log lines to display yet."=> ("هنوز خطی برای نمایش نیست.","საჩვენებელი ხაზები ჯერ არ არის."),
        // ---- Clone ---------------------------------------------------------------
        "Clean clone"=> ("کلون تمیز","სუფთა კლონი"), "Snapshot clone"=> ("کلون اسنپ‌شات","სნეპშოტის კლონი"),
        "Start immediately: on"=> ("اجرای فوری: روشن","დაუყოვნებლივ გაშვება: ჩართული"),
        "Start immediately: off"=> ("اجرای فوری: خاموش","დაუყოვნებლივ გაშვება: გამორთული"),
        "Fast swap"=> ("جایگزینی سریع","სწრაფი ჩანაცვლება"),
 "currently"=> ("اکنون","ამჟამად"),
        "unpublished"=> ("منتشرنشده","გამოუქვეყნებელი"),
 "Port conflict"=> ("تداخل پورت","პორტის კონფლიქტი"),
        // ---- Backup --------------------------------------------------------------
        "Include volumes: on"=> ("شامل ولوم‌ها: روشن","ტომების ჩართვა: ჩართული"),
        "Include volumes: off"=> ("شامل ولوم‌ها: خاموش","ტომების ჩართვა: გამორთული"),
        "No archives found in the destination directory."=> ("آرشیوی در پوشه مقصد پیدا نشد.","დანიშნულების საქაღალდეში არქივები არ არის."),
        "Recent archives"=> ("آرشیوهای اخیر","ბოლო არქივები"),
        "Full (.dockforge.tar.gz)"=> ("کامل (.dockforge.tar.gz)","სრული (.dockforge.tar.gz)"),
        "Quick export (.tar)"=> ("خروجی سریع (.tar)","სწრაფი ექსპორტი (.tar)"),
        // ---- Dashboard -----------------------------------------------------------
        "RUNNING CONTAINERS"=> ("کانتینرهای در حال اجرا","მუშა კონტეინერები"),
        "STOPPED / PAUSED"=> ("متوقف / مکث","გაჩერებული / შეჩერებული"),
        "HOST RESOURCES"=> ("منابع میزبان","ჰოსტის რესურსები"),
        "Inactive workloads"=> ("بارهای غیرفعال","არააქტიური დატვირთვა"),
        "Local image cache"=> ("حافظه ایمیج محلی","ლოკალური იმიჯების ქეში"),
        "Host processor usage"=> ("مصرف پردازنده میزبان","ჰოსტის პროცესორის გამოყენება"),
        "Host RAM in use"=> ("حافظه در حال استفاده","გამოყენებული RAM"),
        "Filesystem / usage"=> ("فایل‌سیستم / مصرف","ფაილური სისტემა / გამოყენება"),
        "CPU"=> ("پردازنده","CPU"), "MEMORY"=> ("حافظه","მეხსიერება"), "ROOT DISK"=> ("دیسک ریشه","ძირითადი დისკი"),
        // ---- Images / volumes / networks ----------------------------------------
        "Service templates"=> ("قالب سرویس‌ها","სერვისის შაბლონები"),
        // ---- Settings / dev tools ------------------------------------------------
        "Build output"=> ("خروجی ساخت","აწყობის შედეგი"),
        // ---- Uppercase state labels --------------------------------------------
        "RUNNING"=> ("در حال اجرا","მუშაობს"), "PAUSED"=> ("متوقف موقت","შეჩერებულია"),
        "RESTARTING"=> ("راه‌اندازی مجدد","გადატვირთვა"), "CREATED"=> ("ساخته‌شده","შექმნილი"),
        "EXITED"=> ("خارج‌شده","გასული"), "DEAD"=> ("از کار افتاده","მკვდარი"),
        "REMOVING"=> ("در حال حذف","წაშლა"), "UNKNOWN"=> ("نامشخص","უცნობი"),
        "HEALTHY"=> ("سالم","ჯანმრთელი"), "UNHEALTHY"=> ("ناسالم","არაჯანსაღი"),
        "STARTING"=> ("در حال شروع","იწყება"),
        "Ungrouped"=> ("بدون گروه","დაუჯგუფებელი"),
        // ---- Container workspace (extended) -------------------------------------
        "Loading containers…"=> ("در حال بارگذاری کانتینرها…","კონტეინერების ჩატვირთვა…"),
        "No containers found"=> ("کانتینری پیدا نشد","კონტეინერები ვერ მოიძებნა"),
        "No matches"=> ("نتیجه‌ای یافت نشد","შედეგი არ არის"),
        "Search"=> ("جستجو","ძიება"), "Sort by"=> ("مرتب‌سازی بر اساس","დალაგება"),
        "Family"=> ("خانواده","ოჯახი"), "Actions"=> ("عملیات","მოქმედებები"),
        "NAME"=> ("نام","სახელი"), "IMAGE"=> ("ایمیج","იმიჯი"), "FAMILY"=> ("خانواده","ოჯახი"),
        "STATE"=> ("وضعیت","სტატუსი"), "ACTIONS"=> ("عملیات","მოქმედებები"),
        "RAM"=> ("حافظه","მეხსიერება"), "NETWORK"=> ("شبکه","ქსელი"), "DISK I/O"=> ("ورودی/خروجی دیسک","დისკის I/O"),
        "block I/O"=> ("ورودی/خروجی دیسک","დისკის I/O"), "cmd:"=> ("فرمان:","ბრძანება:"),
 "Stopping"=> ("در حال توقف","ჩერდება"), "Restarting"=> ("در حال راه‌اندازی مجدد","გადატვირთვა"),
        "Pausing"=> ("در حال مکث","შეჩერება"), "Resuming"=> ("در حال ادامه","გაგრძელება"), "Removing"=> ("در حال حذف","წაშლა"),
        "Gracefully shutting down"=> ("خاموش‌سازی تدریجی","ნაზი გამორთვა"),
        "No host selected"=> ("میزبانی انتخاب نشده","ჰოსტი არ არის არჩეული"),
        "No Host"=> ("بدون میزبان","ჰოსტი არ არის"),
        "used"=> ("استفاده‌شده","გამოყენებული"), "Create"=> ("ایجاد","შექმნა"),
        "UNUSED"=> ("بلااستفاده","გამოუყენებელი"), "IN USE"=> ("در حال استفاده","გამოიყენება"),
        "Pull an image from a registry to get started."=> ("برای شروع یک ایمیج از رجیستری دریافت کنید.","დასაწყისისთვის ჩამოტვირთეთ იმიჯი."),
        "Create a named volume to persist container data across restarts."=> ("برای نگه‌داشتن داده کانتینر میان راه‌اندازی‌های مجدد، یک ولوم نام‌دار بسازید.","მონაცემების შესანარჩუნებლად შექმენით დასახელებული ტომი."),
        "Starting pull…"=> ("در حال آغاز دریافت…","ჩამოტვირთვა იწყება…"),
        "Configure the DockForge workspace and appearance."=> ("پیکربندی محیط کار و ظاهر DockForge.","DockForge-ის სამუშაო სივრცისა და გარეგნობის კონფიგურაცია."),
        "Pick a color theme. Changes apply immediately and are saved for the next launch."=> ("یک پوسته رنگی انتخاب کنید. تغییرات فوراً اعمال و برای اجرای بعدی ذخیره می‌شود.","აირჩიეთ ფერადი თემა. ცვლილებები დაუყოვნებლივ გამოიყენება."),
        "Docker hosts"=> ("میزبان‌های Docker","Docker ჰოსტები"),
        "Manage Docker Engine connections. The active host is used across every page."=> ("اتصال‌های موتور Docker را مدیریت کنید. میزبان فعال در همه صفحه‌ها استفاده می‌شود.","მართეთ Docker Engine-ის კავშირები."),
        "Add host"=> ("افزودن میزبان","ჰოსტის დამატება"),
        "Active"=> ("فعال","აქტიური"), "Active host"=> ("میزبان فعال","აქტიური ჰოსტი"),
        "English"=> ("انگلیسی","ინგლისური"), "Persian"=> ("فارسی","სპარსული"), "Georgian"=> ("گرجی","ქართული"),
        "Default interface language"=> ("زبان پیش‌فرض رابط","ნაგულისხმევი ინტერფეისის ენა"),
        "Right-to-left interface"=> ("رابط راست‌به‌چپ","მარჯვნიდან მარცხნივ ინტერფეისი"),
        "Georgian interface"=> ("رابط گرجی","ქართული ინტერფეისი"),
        "Use host"=> ("انتخاب میزبان","ჰოსტის გამოყენება"),
        "Auto-reconnect"=> ("اتصال مجدد خودکار","ავტომატური ხელახალი დაკავშირება"),
        "Backup & export directory"=> ("پوشه پشتیبان‌گیری و خروجی","სარეზერვო და ექსპორტის საქაღალდე"),
        "Archives, volume backups and exported logs are written here."=> ("آرشیوها، پشتیبان ولوم‌ها و لاگ‌های خروجی اینجا ذخیره می‌شوند.","არქივები, ტომების რეზერვები და ექსპორტირებული ლოგები აქ ინახება."),
        "Leave empty to use the default directory"=> ("برای استفاده از پوشه پیش‌فرض خالی بگذارید","ნაგულისხმევი საქაღალდისთვის ცარიელი დატოვეთ"),
        "Save directory"=> ("ذخیره پوشه","საქაღალდის შენახვა"),
        "Configuration file"=> ("فایل پیکربندی","კონფიგურაციის ფაილი"),
        "ABOUT DOCKFORGE"=> ("درباره داک‌فورج","DockForge-ის შესახებ"),
        "no IPv4"=> ("بدون IPv4","IPv4 არ არის"),
        "recorded container changes"=> ("تغییر ثبت‌شده کانتینر","კონტეინერის ცვლილება"),
        "No filesystem changes found for"=> ("هیچ تغییر فایل‌سیستمی برای این مورد یافت نشد:","ფაილური ცვლილება ვერ მოიძებნა:"),
        "PROJECT"=> ("پروژه","პროექტი"), "Watch mode: on"=> ("حالت پایش: روشن","ზედამხედველობა: ჩართული"),
        "Watch mode: off"=> ("حالت پایش: خاموش","ზედამხედველობა: გამორთული"),
        "No project detected"=> ("پروژه‌ای شناسایی نشد","პროექტი არ არის ამოცნობილი"),
        "Show"=> ("نمایش","ჩვენება"), "Mask"=> ("پوشاندن","დამალვა"),
        "Import"=> ("درون‌ریزی","იმპორტი"), "Export"=> ("خروجی","ექსპორტი"),
        "Up"=> ("اجرا","გაშვება"), "Down"=> ("توقف","გაჩერება"), "Status"=> ("وضعیت","სტატუსი"),
        "Recent logs"=> ("گزارش‌های اخیر","ბოლო ლოგები"),
        "Compose command output appears here."=> ("خروجی فرمان Compose اینجا نمایش داده می‌شود.","Compose-ის გამომავალი აქ გამოჩნდება."),
        "No Docker disk report loaded."=> ("گزارش مصرف دیسک Docker بارگذاری نشده است.","Docker-ის დისკის ანგარიში არ არის ჩატვირთული."),
        "Last exit"=> ("آخرین خروج","ბოლო გასვლა"),
        "exit"=> ("خروج","გასვლა"),
        "driver"=> ("درایور","დრაივერი"),
        "size"=> ("حجم","ზომა"),
        "scope"=> ("دامنه","მასშტაბი"),
        "created"=> ("ایجاد","შექმნილია"),
        "ID"=> ("شناسه","ID"),
        "id"=> ("شناسه","id"),
        "container"=> ("کانتینر","კონტეინერი"),
        "container(s)"=> ("کانتینر","კონტეინერი"),
        _=>return value.into()
    };
    match language{Language::Persian=>fa.into(),Language::Georgian=>ka.into(),Language::English=>value.into()}
}

pub fn text<'a>(value:impl ToString)->iced::widget::Text<'a>{
    let text=iced::widget::text(translate(&value.to_string()));
    if current()==Language::Persian { text.font(iced::Font::with_name("Noto Sans Arabic")).shaping(iced::widget::text::Shaping::Advanced).align_x(iced::alignment::Horizontal::Right) } else { text }
}

pub fn font_for_current()->iced::Font { if current()==Language::Persian { iced::Font::with_name("Noto Sans Arabic") } else { iced::Font::DEFAULT } }

pub fn text_input<'a, Message:Clone>(placeholder:&str,value:&str)->iced::widget::TextInput<'a,Message>{
    let translated=translate(placeholder);
    let input=iced::widget::text_input(&translated,value).font(font_for_current());
    if is_rtl(){input.align_x(iced::alignment::Horizontal::Right)}else{input}
}
