# GG Smooth Suite

مجموعة أدوات مستقلة ومفتوحة المصدر بلغة **Rust** لتحسين Windows 11 للألعاب، وإدارة الأجهزة الخاملة كشبكة خوادم ذكية، ودمج واجهة **Smooth** الزجاجية مع جسر أتمتة **NVIDIA NOCA** الآمن.

A standalone, open-source **Rust** workspace combining Windows 11 gaming optimization, an idle-compute node state machine, **Smooth v0.7.1** glass shell integration, and a safe **NVIDIA NOCA** task bridge.

## مكونات المشروع / Workspace Crates

| Crate | الوصف | Description |
| :--- | :--- | :--- |
| `crates/gg-winopt` | إزالة التطبيقات الزائدة بأمان مع فحص أسماء الحزم، تحسين الأداء (Ultimate Performance / MMCSS / Telemetry / Services)، وتنظيف الجلسات | Windows 11 debloater, gaming optimizer, and session cleanup with strict package allowlist validation |
| `crates/gg-idle-grid` | آلة حالات الأجهزة الخاملة (`GamingActive`, `LockedCooldown`, `IdleServer`, `Preempting`) وحماية الحرارة واختيار العقدة الأنسب | Idle-compute grid state machine with thermal caps and <3s preemption on player arrival |
| `crates/gg-smooth-bridge` | توليد إعدادات Smooth v0.7.1 (`config.toml`) وكتابة تغذية الجلسة الحية ذرياً (`smooth-session.json`) | Smooth v0.7.1 TOML config generator and atomic external-feed writer |
| `crates/gg-noca-bridge` | بناء أوامر `noca-agent` بقائمة بيضاء صارمة وتمرير `argv` آمن ضد حقن الأوامر | Allowlisted, injection-free argv builder for NVIDIA NOCA tasks |
| `crates/gg-cli` | أداة سطر أوامر موحّدة (`gg-suite`) تجمع جميع الوحدات مع دعم `--dry-run` و`--json` | Unified `gg-suite` CLI supporting `--dry-run` and `--json` |

## التجربة الآمنة لواجهة Smooth / Safe Smooth Preview

على Windows 11، استخدم السكربت المرفق لتنزيل `smooth.exe v0.7.1` والتحقق من `SHA256SUMS.txt` وحفظ نسخة احتياطية قبل التشغيل بوضع التجربة `--try` (بدون استبدال شريط المهام أو تعديل ملفات النظام):

```bat
smooth\install-smooth.bat --try
```

للتثبيت الدائم أو الاسترجاع:

```bat
smooth\install-smooth.bat --install
smooth\install-smooth.bat --restore
```

## أوامر `gg-suite` / CLI Examples

```bash
cargo test --workspace
cargo run -p gg-cli -- --json status
cargo run -p gg-cli -- --dry-run winopt apply-all
cargo run -p gg-cli -- --json grid eval --current cooldown --gpu-temp 58 --cpu-temp 45 --idle-secs 600
cargo run -p gg-cli -- --json smooth render-config --lang ar --brand "GG Smooth"
cargo run -p gg-cli -- --json noca plan --pc pc-14 --task-id check-1 --action health-check
```

## ملاحظات أمان ومضادات الغش / Anti-Cheat Safety

- **لا تعطّل TPM 2.0 أو Secure Boot** (مطلوبة لـ Vanguard وFACEIT AC وEA Javelin).
- **اختبر Core Isolation / HVCI** على جهاز واحد قبل تعميمه.
- **لا تحذف Microsoft Store أو Xbox Gaming Services** إذا كنت تشغّل ألعاب Store / Game Pass.
- أداة `gg-winopt` تنشئ نسخة احتياطية لمفتاح MMCSS في `C:\ProgramData\GGSmoothSuite\backups` قبل أي تعديل.
- جميع الأوامر تدعم `--dry-run` للمعاينة الآمنة قبل التنفيذ الفعلي.

## الرخصة / License

Apache-2.0
