[English](README.md) | [简体中文](README_zh.md)

# SlimeNRF 热床温度校准工具

这是 [SlimeVR-Tracker-nRF](https://github.com/jitingcn/SlimeVR-Tracker-nRF)
的实验性配套工具。它以 Bambu Lab 打印机热床作为可控温度源，并通过兼容的
[SlimeVR-Tracker-nRF-Receiver](https://github.com/jitingcn/SlimeVR-Tracker-nRF-Receiver)
读取追踪器温度。

## 实验状态

本项目目前仍属于实验。校准方法的准确性、可重复性和实际用途尚未得到确认，
请勿将其作为生产级校准系统使用。

打印机、追踪器和接收器的固件更新都可能改变本工具依赖的接口。目前尚未系统
验证不同 Bambu Lab 打印机型号、打印机固件、操作系统或 SlimeNRF 固件版本的
兼容性。

## 安全须知

本工具能够控制真实打印机的热床。运行期间切勿让打印机无人看管，应保持打印机
自身的热保护功能开启，并在每次运行后直接在打印机上确认热床目标温度已经恢复
为 0 °C。进程崩溃、断电、USB 故障或网络中断都可能导致软件清理命令无法送达
打印机。

操作真实硬件前，请先使用 GUI 的 **模拟运行** 或 CLI 的 `--dry-run`。本项目
与 Bambu Lab 或 SlimeVR 项目不存在官方隶属或背书关系。

## 功能

- 从 SlimeNRF 接收器 HID 报告流读取追踪器温度。
- 通过 LAN MQTT 发送 Bambu `gcode_line` 载荷控制打印机热床。
- 将校准采样记录为 CSV。
- 可选运行最终 T-Cal 阶段，并且仅在接收器明确确认后发送
  `send all tcal auto off`。

常规校准流程会发现选定的追踪器，依次执行设定的追踪器温度目标，等待所有选定
追踪器在配置的保持时间内进入容差范围，并记录每个收到的采样。自适应模式会
根据实测追踪器升温速度逐步提高热床目标温度。可选的最终阶段会同时等待热床和
追踪器满足条件，再通知接收器关闭自动 T-Cal。

## 要求与兼容性

- 从源码运行时需要 Python 3.13 或更高版本，以及
  [uv](https://docs.astral.sh/uv/)。
- 支持 LAN 模式和 LAN MQTT 访问的 Bambu Lab 打印机。
- 运行兼容版本 SlimeVR-Tracker-nRF 固件的追踪器。
- 提供 USB HID VID:PID `1209:7690` 的兼容
  SlimeVR-Tracker-nRF-Receiver。
- 启用可选的最终 T-Cal 停止阶段时，需要接收器 CDC 串口访问权限。
- 可信的私有局域网；自动发现会主动拒绝公网地址。

当前开发和硬件测试主要在 Linux 上进行。CI 会构建 Windows 二进制文件，但
尚未系统验证 Windows 和 macOS 的硬件兼容性。欢迎在问题报告中提供准确的型号
和固件版本，以及成功或失败的结果。

## 安装

### 独立二进制文件

GitHub Actions 会分别为 Linux x86_64 和 Windows x86_64 构建两个可执行文件：

- `slime-bed-cal`：命令行界面。
- `slime-bed-cal-gui`：本地浏览器图形界面。

从 GitHub Actions 运行记录下载并解压对应平台的 artifact。Linux 下载后的
文件可能需要恢复可执行权限：

```bash
chmod +x slime-bed-cal slime-bed-cal-gui
```

这些二进制文件是未签名的实验构建，因此 Windows SmartScreen 或终端安全软件
可能要求用户进行明确的本地确认。

### 从源码运行

```bash
uv sync --all-groups
```

### Linux HID 权限

安装 udev 规则，使桌面用户无需以 root 身份运行完整应用即可打开接收器：

```bash
echo 'SUBSYSTEM=="hidraw", ATTRS{idVendor}=="1209", ATTRS{idProduct}=="7690", TAG+="uaccess"' \
  | sudo tee /etc/udev/rules.d/99-slimevr-receiver.rules
sudo udevadm control --reload-rules
sudo udevadm trigger
```

安装规则后拔出并重新连接接收器。不同发行版的策略有所区别，不支持
`uaccess` 的系统可能需要使用本地
`GROUP="plugdev", MODE="0660"` 规则。

## 图形界面

启动本地 GUI：

```bash
uv run slime-bed-cal-gui
```

工具会自动打开浏览器窗口。服务仅监听 `127.0.0.1`；如果浏览器没有自动
打开，请使用终端中打印的地址。每个会改变硬件状态的 API 请求还必须携带嵌入
本地页面的随机会话令牌。

右上角的 `EN` / `中文` 按钮可以即时切换完整的简体中文和英文界面。语言
选择保存在当前浏览器中，切换语言不会中断正在运行的硬件任务。

常规操作流程：

1. 添加打印机，填写名称和 LAN 访问码。
2. 留空 IP 地址以自动发现局域网打印机；网络中存在多台打印机时可手动填写。
3. 使用 **检测打印机** 和 **读取追踪器** 验证两个设备。
4. 设置温度范围和保持时间，然后开始校准。

打印机序列号是可选项，工具会自动检测。默认接受 Bambu LAN 自签名证书；只有
端点证书链能够被当前计算机信任时，才应开启公共 CA 验证。保存多台打印机后，
它们会出现在设备选择器中。

运行期间会锁定冲突控件，但 **停止并关闭热床** 始终保持可用。停止请求是协作
式的：活动读取循环先退出，然后现有清理路径关闭热床并断开 MQTT，最后 GUI
才会报告任务已经停止。

**模拟运行** 使用 dry-run 打印机和模拟追踪器温度执行完整 GUI 校准流程。它会
缩短等待阶段，不会连接打印机或接收器，也不会写入配置的 CSV，因此可以在操作
硬件前预览启动、进度、停止和清理行为。CLI 继续保留仅模拟打印机侧的
`--dry-run` 行为。

GUI 与 CLI 共用 `slime-bed-cal.toml`。使用其他文件或禁止自动打开浏览器：

```bash
uv run slime-bed-cal-gui --config slime-bed-cal.workshop.local.toml
uv run slime-bed-cal-gui --no-browser
```

## 命令行界面

读取追踪器温度：

```bash
uv run slime-bed-cal --mode read-temp
```

运行校准：

```bash
BAMBU_ACCESS_CODE=DUMMY_ACCESS_CODE \
  uv run slime-bed-cal --mode calibrate --csv-path temp_cal.csv
```

上面的值是占位符，请替换为打印机 LAN 访问码。

重复使用时，可把打印机设置保存在本地配置文件中：

```bash
cp slime-bed-cal.example.toml slime-bed-cal.toml
```

`slime-bed-cal.toml`、`slime-bed-cal*.local.toml` 和 `.env*` 已被 Git
忽略。它们可能包含凭据，不能提交。编辑默认配置：

```toml
[printer]
host = "192.168.1.123"
access_code = "DUMMY_ACCESS_CODE"
# serial 是可选项；CLI 会从打印机 TLS 证书自动检测。
```

之后无需重复输入凭据：

```bash
uv run slime-bed-cal --mode printer-status
```

配置多台打印机时，使用 `[[printers]]` 并为每台打印机设置 `id`、`name`
或两者：

```toml
[[printers]]
id = "left-bed"
name = "Left Bambu"
host = "192.168.1.123"
access_code = "DUMMY_LEFT_ACCESS_CODE"

[[printers]]
id = "right-bed"
name = "Right Bambu"
host = "192.168.1.124"
access_code = "DUMMY_RIGHT_ACCESS_CODE"
```

通过 ID 或名称选择：

```bash
uv run slime-bed-cal --mode printer-status --printer-id left-bed
uv run slime-bed-cal --mode printer-status --printer-name "Right Bambu"
```

如果配置包含多台打印机但没有选中任何一台，CLI 会在 MQTT 认证前停止，并要求
提供 `--printer-id` 或 `--printer-name`。

命令行选项和 `BAMBU_*` 环境变量会覆盖配置文件。使用
`--config other-file.toml` 加载其他配置路径。

省略 `BAMBU_HOST` / `--host` 时，CLI 会在私有本地 IPv4 网络中搜索 Bambu
打印机。如果只发现一台，主机和序列号都会自动选中；如果发现多台，请手动指定
主机：

```bash
uv run slime-bed-cal --mode printer-status \
  --host 192.168.1.123 \
  --access-code DUMMY_ACCESS_CODE
```

已知主机但省略 `BAMBU_SERIAL` / `--serial` 时，工具会从打印机 MQTT TLS
证书自动检测序列号，并以 UDP LAN 发现作为后备。只有两种检测方式都被阻止时，
才需要手动传入：

```bash
BAMBU_SERIAL=DUMMY_PRINTER_SERIAL
```

打印机 LAN MQTT 主题包含序列号，因此内部仍需要它：
`device/<serial>/request` 和 `device/<serial>/report`。

如需更强的局域网身份验证，可固定打印机证书指纹。默认可信局域网流程不强制
要求；配置 `tls_fingerprint` 后仍可自动检测序列号：

```toml
[printer]
host = "192.168.1.123"
access_code = "DUMMY_ACCESS_CODE"
tls_fingerprint = "DUMMY_SHA256_CERT_FINGERPRINT"
```

多数 Bambu LAN MQTT 端点使用打印机本地自签名证书，这对该流程是正常现象。
连接仍经过 TLS 加密，但证书不链接公共 CA，因此普通 CA 验证会失败。CLI 默认
允许在可信私有局域网中使用此类证书。

在 MQTT 认证之前，默认自签名模式仍受到限制：主机只能解析为私有或链路本地
地址，TLS 证书必须符合 Bambu 打印机证书特征，MQTT 连接使用已经验证的数字
局域网地址，并且证书主题序列号必须与配置或自动检测值一致。如果设置了
`tls_fingerprint`，证书指纹也必须匹配。只有打印机端点提供当前计算机能够
验证的证书链时，才使用 `--verify-tls` 或 `insecure_tls = false`。

在不改变热床温度的情况下检查局域网打印机发现：

```bash
uv run slime-bed-cal --mode printer-status \
  --access-code DUMMY_ACCESS_CODE
```

网络中有多台打印机时，此命令应在 MQTT 状态读取前停止，并要求提供
`BAMBU_HOST` / `--host`。

明确检查一台打印机且不改变热床温度：

```bash
uv run slime-bed-cal --mode printer-status \
  --host 192.168.1.123 \
  --access-code DUMMY_ACCESS_CODE
```

仅 dry-run 打印机 MQTT 侧，不接触硬件：

```bash
uv run slime-bed-cal --mode printer-status \
  --access-code DUMMY_ACCESS_CODE --dry-run
uv run slime-bed-cal --mode set-bed \
  --access-code DUMMY_ACCESS_CODE --dry-run --set-bed-temp 41
uv run slime-bed-cal --mode ramp \
  --access-code DUMMY_ACCESS_CODE --dry-run \
  --start-temp 25 --end-temp 45
```

## CSV 输出

校准流程拒绝覆盖已有 CSV 文件。每一行包含：

| 列 | 含义 |
| --- | --- |
| `elapsed_s` | 从校准开始计算的单调时钟秒数 |
| `target_c` | 当前追踪器温度目标 |
| `tracker_id` | 接收器分配的追踪器 ID |
| `temp_c` | 解码后的追踪器温度，单位为摄氏度 |
| `packet_type` | SlimeNRF HID 数据包类型 |
| `raw_temp` | 原始编码温度字节 |
| `rssi` | 接收器原始 RSSI 字段 |

CSV 是实验测量数据，不能证明追踪器温度模型准确。得出结论前应比较多次升温和
降温运行，并把追踪器、接收器和打印机固件版本与文件一起记录。

## 安全与隐私

- GUI 仅绑定 `127.0.0.1`，并使用每个进程随机生成的会话令牌保护 API。
- 打印机 LAN 访问码以 TOML 保存在本地，GUI API 不会将其返回。
- 日志会掩码已知的打印机和接收器序列号，但分享前仍应检查，因为本地网络详情
  也可能属于敏感运行信息。
- 只有已经验证的私有或链路本地目标可以使用 Bambu 自签名证书。需要更强局域网
  身份验证时，请配置证书指纹。

安全问题请按照 [SECURITY.md](SECURITY.md) 报告。

## 开发

```bash
uv sync --all-groups
uv run python -m pytest
uv run ruff check .
uv run ruff format --check .
uv run basedpyright
uv build
uv run pyinstaller --clean --noconfirm slime-bed-cal.spec
```

PyInstaller spec 会同时构建 `slime-bed-cal` 和 `slime-bed-cal-gui`。
GitHub Actions 在 Linux 和 Windows 上运行同一 spec，并将两个可执行文件作为
平台 artifact 上传。Linux 二进制构建还需要 `patchelf`；spec 会清除打包
Python 共享库的可执行栈标记，使产物可以在强化内核上启动。

提交拉取请求前请阅读 [CONTRIBUTING.md](CONTRIBUTING.md)。问题报告应包含操作
系统，以及准确的打印机、追踪器和接收器固件版本，并删除凭据和设备标识。

## 许可证

本项目采用 [MIT License](LICENSE)。
