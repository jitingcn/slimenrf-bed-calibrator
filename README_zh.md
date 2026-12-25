[English](README.md) | [简体中文](README_zh.md)

# SlimeNRF 热床温漂校准台

[SlimeVR-Tracker-nRF](https://github.com/jitingcn/SlimeVR-Tracker-nRF)
的实验性配套校准工作台。通过局域网控制 Bambu Lab 打印机热床作为可控热源，同时经由
[SlimeVR-Tracker-nRF-Receiver](https://github.com/jitingcn/SlimeVR-Tracker-nRF-Receiver)
实时读取追踪器温度。

项目采用共享 Rust 核心引擎（`bedcal-core`）、Native Shell（`nsh` 0.11.0）界面层，以及本地回环 Web 服务与 CLI 工具（`slime-bed-cal`）。同时支持 Windows 原生桌面、Linux 原生桌面、本地浏览器 Web 界面与命令行运行。

## 实验状态

本项目仍处于实验阶段。校准方法的精度、可重复性与实际收益尚未在全部硬件组合中得到充分证实，请勿将其视为生产级校准系统。

打印机、追踪器和接收器的固件更新可能改变本工具所依赖的接口，使用前请在目标设备与固件版本上核实行为。

## 安全须知

本工具直接控制真实打印机热床。运行期间切勿让打印机无人值守，必须保持打印机自身热保护开启，并在每次运行后直接在打印机屏幕确认热床目标温度归零（`0 °C`）。程序异常退出、断电、USB 断开或网络中断都可能阻止软件关火指令送达打印机。

操作真实硬件前，请先启用界面的 **模拟模式**（本地热力学模型 40× 加速，不发送任何真实加热指令）或 CLI 的 `--dry-run` 预演流程。本项目与 Bambu Lab 或 SlimeVR 无任何官方关联或背书。

## 核心控温与恒温保持改进

- **环境温度自适应恒速升温**：闭环串级控制器综合前馈、75 秒滑动窗口最小二乘斜率估计（`dT/dt`）与环境热损扰动观测器（`d_hat ∈ [-8, +25] °C`），并在升温滞后、被动降温滞后及热床安全上限处执行抗积分饱和。无论冬季低温房间、常温环境、封箱高温还是中途冷风扰动，均能将追踪器升温速率稳定控制在设定值（默认 `0.5 °C/min`，远低于 SlimeNRF 固件 `2.4 °C/min` 采样丢弃阈值）。
- **匹配固件 45 °C 截断上限**：默认目标终温设为 `44.5 °C`。SlimeNRF 固件默认 T-Cal 温度区间为 `[10, 45) °C`（`0.5 °C` 分箱），`≥ 45.0 °C` 的采样会被固件丢弃。
- **精确恒温保持计时**：独立保持状态机区分追踪器均温与单点上下界以兼容热床表面温差，引入 `0.5 °C` 施密特滞回防止 HID 半度量化跳动误清零；短暂无线掉包时暂停计时并保留已累计的有效保持时长，超过总容忍上限才重置。
- **磁性热床负温保护**：检测到磁性热床诱发追踪器磁力计干扰导致的负温反号读数时立即拒绝或中止加热，并提示先执行 `send all mag off`。
- **可靠关火清理**：点击停止、Ctrl-C、关闭窗口、运行出错或正常结束均会发送 `M104 S0` 与 `M140 S0`（含限时重连与状态回执校验），并在界面明确显示热床归零是否已确认。`--keep-heat` 仅在正常完成时生效，不会跳过停止或故障保护关火。

## 支持形态

| 形态 | 入口 | 说明 |
| --- | --- | --- |
| **Windows 原生桌面** | `nsh package --target windows` | 原生 Win32 界面 + 进程内 Rust HID/CDC/MQTT 桥接（`bedcal-native`）。 |
| **Linux 原生桌面** | `nsh package --target linux` | 原生 GTK 4 界面 + 进程内 Rust HID/CDC/MQTT 桥接（`bedcal-native`）。 |
| **本地回环 Web 界面** | `slime-bed-cal web` | 严格绑定 `127.0.0.1`，全路由校验 `Host` 防 DNS 重绑定，所有读写 API 需随机会话令牌，严格 CSP，WebSocket 首帧鉴权推送实时曲线。 |
| **命令行 CLI** | `slime-bed-cal <子命令>` | 支持 `discover`、`printer-status`、`read-temp`、`calibrate`、`set-bed`、`ramp`、`send-tcal-off`、`web`。 |

## 环境要求

- 在可信私有局域网内开启 LAN Only 模式的 Bambu Lab 打印机。
- 运行兼容 SlimeVR-Tracker-nRF 固件的追踪器。
- 提供 USB HID `1209:7690` 的兼容 SlimeVR-Tracker-nRF-Receiver（启用终温自动关闭 T-Cal 时需 USB CDC 串口）。
- 源码构建需要 Rust（2024 edition、`cargo`）、`nsh 0.11.0`，Linux 构建另需 GTK 4 开发库。

### Linux USB HID 权限配置

安装 udev 规则以便普通桌面用户打开接收器，无需使用 root 运行：

```bash
echo 'SUBSYSTEM=="hidraw", ATTRS{idVendor}=="1209", ATTRS{idProduct}=="7690", TAG+="uaccess"' \
  | sudo tee /etc/udev/rules.d/99-slimevr-receiver.rules
sudo udevadm control --reload-rules
sudo udevadm trigger
```

安装后重新插拔接收器。

## 快速开始

### 源码运行原生桌面应用

```bash
nsh run
```

### 运行本地回环 Web 界面

打包 Web 静态资源后启动 `slime-bed-cal web`：

```bash
nsh package --target web -o web-dist
cargo run -p bedcal-server -- web
```

构建内嵌 Web 界面的单文件可执行程序：

```bash
nsh package --target web -o web-dist
cargo build --release -p bedcal-server --features embed-web
./target/release/slime-bed-cal web
```

常用参数：

```bash
slime-bed-cal web --port 8765 --no-browser
slime-bed-cal web --config path/to/slime-bed-cal.toml
```

### 界面使用流程

1. 在左侧设备栏（窄窗口为左上角菜单抽屉）点击 **管理 / 扫描…**，一键扫描局域网 Bambu 打印机或手动填写 IP，输入 LAN 访问码并保存。
2. 确认 SlimeNRF HID 接收器检测状态，并选择（或保持自动检测）用于终温后发送 `send all tcal auto off` 的接收器 USB 串口。
3. 使用 **测试打印机** 与 **检测追踪器** 自检连接，或打开 **模拟模式** 预览升温与保持曲线。
4. 在 **校准参数** 标签页选择 **平滑恒速升温（推荐）** 或 **阶梯分段保持**，确认终温（默认 `44.5 °C`）、速率、保持时长与热床上限，点击 **开始校准**。
5. 运行全程可随时点击 **紧急停止并关热床**；切换 `中文` / `EN` 或浅色/深色主题不会中断当前任务。

## 配置文件（`slime-bed-cal.toml`）

原生桌面、本地 Web 与 CLI 共用同一份 `slime-bed-cal.toml`（完整兼容原有 `[printer]` 与 `[[printers]]` 格式）。查找顺序：`--config`、`SLIME_BED_CAL_CONFIG`、`./slime-bed-cal.toml`，随后是系统配置目录（Linux 为 `~/.config/slimenrf-bed-calibrator/slime-bed-cal.toml`，Windows 为 `%APPDATA%\slimenrf-bed-calibrator\slime-bed-cal.toml`）。

```bash
cp slime-bed-cal.example.toml slime-bed-cal.toml
```

`slime-bed-cal.toml`、`slime-bed-cal*.local.toml` 和 `.env*` 已加入 `.gitignore`，切勿提交凭据。

```toml
[[printers]]
id = "lab-a1"
name = "Bambu A1"
host = "192.168.1.123"
access_code = "DUMMY_ACCESS_CODE"
# serial 可留空，连接时会从打印机局域网 TLS 证书自动识别。
# tls_fingerprint = "OPTIONAL_SHA256_HEX"
```

## CLI 示例

```bash
# 扫描私有局域网中的 Bambu 打印机
slime-bed-cal discover

# 检查打印机 MQTT 连接与当前热床温度
slime-bed-cal printer-status --printer-id lab-a1

# 读取 10 秒追踪器温度
slime-bed-cal read-temp --seconds 10

# 命令行运行本地热力学模拟
slime-bed-cal calibrate --dry-run --end 34 --final-hold 60

# 平滑恒速升温校准并导出 CSV
slime-bed-cal calibrate --printer-id lab-a1 --mode smooth --rate 0.5 --end 44.5 --final-hold 180 --csv temp_cal.csv

# 阶梯分段保持校准
slime-bed-cal calibrate --printer-id lab-a1 --mode step --step 2.0 --step-hold 120 --end 44.5 --final-hold 180

# 手动发送接收器 T-Cal 关闭指令（禁止 1200 波特率以防误触发 USB DFU）
slime-bed-cal send-tcal-off
```

## CSV 记录字段

程序拒绝覆盖已有 CSV 文件。字段如下：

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

## 安全与隐私

- 本地 Web 界面仅监听 `127.0.0.1`，所有路由严格验证 `Host: 127.0.0.1:<port>` 防止 DNS 重绑定；全部 `/api/*` 读写接口均需通过常量时间比对的 256 位 `X-Slime-Cal-Token` 会话令牌；变更请求与 WebSocket 升级严格校验 `Origin` 与 `Sec-Fetch-Site`，并启用严格 CSP（`style-src 'self'`、`object-src 'none'`、`frame-ancestors 'none'`）。
- 访问码与完整序列号不会通过 HTTP 或原生桥接返回给前端；配置文件采用原子替换写入，Unix 下创建即设为 `0600` 权限。
- Bambu 局域网连接无条件拒绝公网/环回地址（含 IPv4 映射 IPv6），自签名模式下校验 BBL 签发者、证书序列号与真实 TLS 签名，并支持可选 SHA-256 指纹锁定。
- 串口工具永久禁止 `1200` 波特率，避免意外触发 nRF52 接收器进入 USB DFU。

安全问题请按 [SECURITY.md](SECURITY.md) 说明报告。

## 开发与打包

```bash
# Rust 测试与严格 Clippy 检查
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --manifest-path ext/bedcal-native/Cargo.toml --all-targets -- -D warnings

# NSH 类型检查、打包校验与无头界面测试（务必指定临时配置文件）
nsh check
nsh build
SLIME_BED_CAL_CONFIG=/tmp/bedcal-test.toml nsh test App.test.tsx

# 打包各平台产物
nsh package --target web -o web-dist
nsh package --target linux
nsh package --target windows
cargo build --release -p bedcal-server --features embed-web
```

## 许可证

采用 [MIT License](LICENSE) 开源许可。
