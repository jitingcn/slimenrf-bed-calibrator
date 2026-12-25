[English](README.md) | [简体中文](README_zh.md)

# SlimeNRF 热床温漂校准台

面向 [SlimeVR-Tracker-nRF](https://github.com/jitingcn/SlimeVR-Tracker-nRF) 的精密热床温漂校准工作台。通过私有局域网闭环控制 Bambu Lab 打印机热床作为可控热源，同时经由 [SlimeVR-Tracker-nRF-Receiver](https://github.com/jitingcn/SlimeVR-Tracker-nRF-Receiver) 的 USB HID 接口实时采集全部追踪器温度。

项目采用共享 Rust 控温核心（`bedcal-core`）、Native Shell（`nsh` 0.11.0）原生界面、内嵌前端的单文件本地 Web 服务与命令行工具（`slime-bed-cal`），完整覆盖 Windows 原生桌面、Linux 原生桌面、本地浏览器与 CLI。

![SlimeNRF 热床温漂校准台浅色工作台](docs/screenshots/workbench-light-zh.png)

> [!WARNING]
> **实验状态提示。** 校准方法的精度、可重复性与实际收益尚未在全部硬件组合中得到充分证实，请勿将其视为生产级校准系统。

> [!CAUTION]
> **真实热床安全须知。** 运行期间切勿让打印机无人值守，必须保持打印机自身热保护开启，并在每次结束后直接在打印机屏幕确认热床目标温度归零（`0 °C`）。首次使用或修改参数前，请先开启界面 **模拟模式**（40× 本地热力学仿真，不发任何真实加热指令）预演全流程。本项目与 Bambu Lab 或 SlimeVR 无官方关联或背书。

---

## 解决什么问题

SlimeNRF 固件的陀螺仪温度校准（`T-Cal`）要求追踪器在 `[10, 45) °C` 区间内缓慢平稳升温，升温速率超过 `2.4 °C/min` 或温度达到 `45.0 °C` 时采样会被丢弃。旧版固定温差偏置在冬季低温、夏季高温或更换隔热垫时升温速率极易漂移，恒温计时也容易被半度量化跳动反复打断。

| 常见痛点 | `bedcal-core` 解决方案 |
| --- | --- |
| **不同室温下升温忽快忽慢** | 闭环串级控制器结合前馈、75 秒滑动窗口最小二乘斜率估计（`dT/dt`）与自适应环境热损观测器（`d_hat ∈ [-8, +25] °C`）及抗积分饱和，在冷室、封箱高温与中途冷风下稳定保持 `0.5 °C/min`。 |
| **恒温保持时间不准确** | 独立保持状态机分离均温与单点边界以兼容热床表面温差，加入 `0.5 °C` 施密特滞回抵御 HID 量化抖动，短暂无线掉包时暂停计时而不清零已累计有效时长。 |
| **终温超过固件采样上限** | 默认目标终温设为 `44.5 °C`，贴合 SlimeNRF 默认 `[10, 45) °C` 分箱范围，避免冲过 `45.0 °C` 丢弃阈值。 |
| **磁性热床导致负温异常** | 检测到磁性热床诱发磁力计干扰产生的负温读数时立即中止加热，并提示先执行 `send all mag off`。 |
| **可靠关床安全收尾** | 停止、Ctrl-C、关闭窗口、异常报错与正常完成均强制下发 `M104 S0` 与 `M140 S0` 并回查状态，在顶部横幅明确反馈热床归零是否已确认。 |

---

## 三步快速上手

### 第一步：直接下载预编译发布包（无需安装编译环境）

前往 [GitHub Releases](https://github.com/jitingcn/slimenrf-bed-calibrator/releases) 下载对应平台压缩包：

- **Windows x86_64**（`slimenrf-bed-calibrator-*-windows-x86_64.zip`）
  - 原生桌面应用：直接双击运行 `SlimeNRF Bed Calibrator\SlimeNRF Bed Calibrator.exe`
  - 单文件 Web 服务 / CLI：终端运行 `slime-bed-cal.exe web`
- **Linux x86_64**（`slimenrf-bed-calibrator-*-linux-x86_64.tar.gz`）
  - 原生桌面应用：运行 `SlimeNRF Bed Calibrator/SlimeNRF Bed Calibrator`（需 GTK 4.14+，例如 Ubuntu 24.04+）
  - 单文件 Web 服务 / CLI：运行 `./slime-bed-cal web`

Linux 用户首次连接 SlimeNRF 接收器前，建议配置一次 udev 规则以免 root 运行：

```bash
echo 'SUBSYSTEM=="hidraw", ATTRS{idVendor}=="1209", ATTRS{idProduct}=="7690", TAG+="uaccess"' \
  | sudo tee /etc/udev/rules.d/99-slimevr-receiver.rules
sudo udevadm control --reload-rules && sudo udevadm trigger
```

配置完成后重新插拔接收器即可生效。

### 第二步：零风险模拟预演（不接触真实硬件）

1. 打开 **SlimeNRF 热床温漂校准台**（或运行 `slime-bed-cal web` 并在浏览器访问终端输出的 `http://127.0.0.1:<端口>`）。
2. 打开顶部状态栏的 **模拟模式** 开关，可按需调整 **模拟室温**（例如调至 `15 °C` 观察冷室补偿）。
3. 点击 **开始校准**，即可以 40× 加速实时观察追踪器均温/极差包络带、环境补偿值、热床设定阶梯与运行日志；随时点击 **紧急停止并关热床** 确认安全关床反馈。

### 第三步：连接真实设备开始校准

1. 在私有局域网内为 Bambu Lab 打印机开启 **仅局域网模式（LAN Only Mode）**，记下 8 位 **访问码（Access Code）**。
2. 点击左侧设备栏的 **管理 / 扫描…**（窄窗口点击左上角菜单），一键扫描局域网打印机并填入访问码保存。
3. 插入 SlimeNRF USB HID 接收器（`1209:7690`），点击 **测试打印机** 与 **检测追踪器** 确认双链路正常。
4. 在 **校准参数** 标签页选择 **平滑恒速升温（推荐）**（默认 `0.5 °C/min` 升至 `44.5 °C`，终温保持 `180 s`）或 **阶梯分段保持**，关闭 **模拟模式** 后点击 **开始校准**。

---

## 界面一览

### 实时热力学工作台（浅色 / 深色双主题）

支持随时在 **跟随系统 / 浅色 / 深色** 主题以及 **中文 / EN** 界面语言之间无缝切换，不会中断正在运行的校准任务。

![SlimeNRF 热床温漂校准台深色工作台](docs/screenshots/workbench-dark-zh.png)

### 追踪器实时读数与运行前筛选

逐枚展示每颗在线追踪器的实时温度、距当前阶段目标温差、无线信号强度（`RSSI`）与数据新鲜度。开始校准前可直接点击卡片排除不需要参与控温判定的追踪器。

![追踪器实时状态网格](docs/screenshots/trackers-zh.png)

### 双控温模式与参数调校

支持 **平滑恒速升温（推荐）** 与 **阶梯分段保持** 两种工作模式；核心温度、速率、保持时长、热床安全上限与 CSV 导出路径一目了然，进阶容差、掉包暂停阈值与终温自动关闭 T-Cal 选项收纳于可折叠高级区域。

![校准参数配置页面](docs/screenshots/profile-zh.png)

---

## 运行形态与安全设计

| 形态 | 启动入口 | 特点 |
| --- | --- | --- |
| **Windows 原生桌面** | `SlimeNRF Bed Calibrator.exe` | 原生 Win32 界面 + 进程内 Rust HID/CDC/MQTT 引擎（`bedcal-native`）。 |
| **Linux 原生桌面** | `SlimeNRF Bed Calibrator` | 原生 GTK 4 界面 + 进程内 Rust HID/CDC/MQTT 引擎（`bedcal-native`）。 |
| **本地回环 Web 界面** | `slime-bed-cal web` | 单文件内嵌 NSH Web 资源，仅监听 `127.0.0.1`，任意本地浏览器可用。 |
| **命令行 CLI** | `slime-bed-cal <子命令>` | 支持 `discover`、`printer-status`、`read-temp`、`calibrate`、`set-bed`、`ramp`、`send-tcal-off`、`web`。 |

### 安全与隐私保障

- **本地回环隔离**：Web 服务严格绑定 `127.0.0.1`，全路由校验精确 `Host: 127.0.0.1:<端口>` 防止 DNS 重绑定；全部 `/api/*` 读写接口要求进程级 256 位随机 `X-Slime-Cal-Token`，变更请求与 WebSocket 升级校验 `Origin` 与 `Sec-Fetch-Site`，并启用严格 CSP。
- **凭据不回显**：打印机访问码与完整序列号不会经由 HTTP 或原生桥接返回前端；配置文件采用原子替换写入并在 Unix 上默认设为 `0600` 权限，`slime-bed-cal.toml` 默认忽略提交。
- **Bambu 局域网 TLS 校验**：拒绝非局域网地址（含 IPv4 映射 IPv6），自签名模式下校验 BBL 签发者、证书序列号与真实 TLS 签名，并支持可选 SHA-256 指纹固定。
- **USB DFU 防误触**：串口命令永久拒绝 `1200` 波特率，避免误触 nRF52 接收器进入 Bootloader。

安全问题请按 [SECURITY.md](SECURITY.md) 指引反馈。

---

## 配置文件与命令行用法

原生桌面、本地 Web 与 CLI 共用同一份 `slime-bed-cal.toml`（查找顺序：`--config`、`SLIME_BED_CAL_CONFIG`、`./slime-bed-cal.toml`，随后为系统配置目录 Linux `~/.config/slimenrf-bed-calibrator/slime-bed-cal.toml` 或 Windows `%APPDATA%\slimenrf-bed-calibrator\slime-bed-cal.toml`）。

```toml
[[printers]]
id = "lab-a1"
name = "Bambu A1"
host = "192.168.1.123"
access_code = "DUMMY_ACCESS_CODE"
# serial 留空时会在连接阶段从打印机局域网 TLS 证书自动提取。
# tls_fingerprint = "OPTIONAL_SHA256_HEX"
```

```bash
# 扫描局域网 Bambu 打印机
slime-bed-cal discover

# 指定端口启动本地 Web 界面
slime-bed-cal web --port 8765

# 命令行运行 40× 本地热力学仿真（不接触硬件）
slime-bed-cal calibrate --dry-run --sim-ambient 15 --end 44.5 --final-hold 180

# 平滑恒速升温校准并保存 CSV 记录
slime-bed-cal calibrate --printer-id lab-a1 --mode smooth --rate 0.5 --end 44.5 --final-hold 180 --csv temp_cal.csv

# 阶梯分段保持校准
slime-bed-cal calibrate --printer-id lab-a1 --mode step --step 2.0 --step-hold 120 --end 44.5 --final-hold 180

# 手动向接收器发送 T-Cal 自动关闭命令
slime-bed-cal send-tcal-off
```

<details>
<summary><strong>CSV 导出字段说明</strong>（拒绝覆盖已有文件）</summary>

| 字段 | 说明 |
| --- | --- |
| `elapsed_s` | 自校准启动起的单调秒数 |
| `phase` | 当前阶段（`ramping`、`holding`、`paused_stale`、`final_hold` 等） |
| `target_c` | 当前阶段目标温度（°C） |
| `bed_actual_c` | 打印机上报的热床实测温度（°C） |
| `bed_target_c` | 当前下发的整数热床设定温度（°C） |
| `rate_c_per_min` | 滑动窗口最小二乘实测追踪器升温速率（°C/min） |
| `hold_elapsed_s` | 已累计的有效恒温保持秒数 |
| `tracker_id` | 接收器分配的追踪器编号 |
| `temp_c` | 解码后的追踪器温度（°C） |
| `packet_type` | SlimeNRF HID 数据包类型（`0` 或 `2`） |
| `raw_temp` | 原始温度编码字节 |
| `rssi` | 原始接收器 RSSI 字段 |

</details>

<details>
<summary><strong>从源码构建与打包</strong>（Rust 2024 + NSH 0.11.0）</summary>

环境依赖：Rust 稳定版（2024 edition）、`nsh 0.11.0`，Linux 需安装 GTK 4 与 udev 开发库（`libgtk-4-dev libudev-dev pkg-config`）。

```bash
# 直接运行原生桌面应用
nsh run

# 运行 Rust 单元测试与 Clippy
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --manifest-path ext/bedcal-native/Cargo.toml --all-targets -- -D warnings

# 运行 NSH 类型检查、打包校验与无头 UI 测试（指定临时配置）
nsh check
nsh build
SLIME_BED_CAL_CONFIG=/tmp/bedcal-test.toml nsh test App.test.tsx

# 打包 Web 资源并编译内嵌前端的单文件 Web/CLI 程序
nsh package --target web -o web-dist
cargo build --release -p bedcal-server --features embed-web

# 打包各平台原生桌面分发包
nsh package --target linux
nsh package --target windows
```

</details>

## 许可证

采用 [MIT License](LICENSE) 开源许可。
