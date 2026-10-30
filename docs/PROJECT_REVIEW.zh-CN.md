# OmniIsle 项目评估与重新发布建议

评估日期：2026-10-30。评估对象为当前工作区，包括未提交和未跟踪的新模块，而非仅 HEAD。

**结论：下一版建议保留 Tauri 2、React 和 Rust。优先重构任务执行核心、配置持久化和发布流程。现有代码没有显示出必须迁移 WinUI 3 或更换后端语言的技术障碍。**

这一判断以继续提供“Windows 右键触发个人脚本 + 托盘常驻 + 灵动岛状态面板”为前提。若产品目标改为大型 Windows 原生工作台，或明确要求消除 WebView2，则需要重新评估 UI 技术选择。

## 1. 当前项目是什么

```text
Explorer 右键 / 托盘 / 开机启动
                 ↓
         Tauri 单实例与参数转发
                 ↓
       Rust 启动请求队列（内存）
                 ↓ take_startup_job
       React 执行队列（内存）
                 ↓ run_script
       Rust 进程调用与输出读取
                 ↓
       Python / Node / javac、java / GCC、G++
                 ↓ script-log + 命令返回值
       React 状态、日志、窗口动画
```

这里的“后端”是本机 Rust 核心，没有独立 HTTP 服务、远程服务器或数据库。Python、Node、Java、GCC 是用户脚本的外部运行时，不是 OmniIsle 自身的服务端。

| 部分 | 当前实现 | 判断 |
| --- | --- | --- |
| 桌面宿主 | Tauri 2.10.3、托盘、单实例 | 可以继续使用 |
| UI | React 19、TypeScript、Framer Motion、Vite 8 | 适合目前自定义悬浮面板，依赖需要维护 |
| 本机核心 | Rust、std::process、Windows API、winreg | 能覆盖当前功能，应调整职责和可靠性 |
| 脚本模型 | 文件名 + 标签，以扩展名选择运行时 | 对复杂自动化配置不够表达，需要演进 |
| 数据 | 多个 JSON、数据目录指针、脚本文件 | 当前规模可保留，补齐原子写入与版本迁移 |
| 系统集成 | HKCU 静态菜单、Run 启动项 | 基础方案可用，新版菜单另做扩展 |
| 发布 | 本地构建、已有 EXE/MSI | 仓库内未发现 CI 发布工作流、更新链路和自定义卸载清理配置 |

**现有重构值得保留。** 原先约 2300 行的 Rust 入口已拆成 commands、runner、paths、config、catalog、registry 等模块；前端有 api.ts、types.ts 和独立面板；新增了 FIFO 启动请求队列、输出捕获限制、子进程退出处理和迁移相关测试。问题已从“大文件”转为“职责边界仍未完全分离”。

App.tsx 仍有 1067 行，同时承担任务调度、设置保存、日志监听、原生窗口交互和动画状态；SettingsPanel.tsx 为 477 行，传入大量状态和回调。拆文件之后，下一步应明确状态归属和模块接口。

## 2. Tauri 是否应转成 WinUI 3

**当前不建议迁移。** 现有产品的核心 UI 是自定义透明悬浮面板，而不是大量标准 Windows 控件。迁移会重写 React/Framer Motion 界面、交互状态、事件桥接和打包流程，但不会自动修复进程、配置和菜单问题。

| 维度 | 保留 Tauri | 迁移 WinUI 3 |
| --- | --- | --- |
| 现有成果复用 | React UI 和 Rust 核心继续使用 | UI 需要重写，Rust 需桥接或重写 |
| 灵动岛形态 | 已有透明窗口与动画实现，继续验证即可 | 需验证透明、阴影、点击命中、焦点和动画 |
| 标准 Windows 控件与材质 | 需要自行实现或调用原生 API | 有原生控件和系统材质接口的优势 |
| 托盘、进程、注册表 | 已经实现，Rust 可直接调用 Windows API | 同样需要具体实现与测试 |
| Windows 11 新版右键菜单 | 另做 Shell 扩展 | 仍需另做 Shell 扩展 |
| 部署依赖 | WebView2，安装器可处理运行时安装 | Windows App SDK；选 C# 时还要考虑 .NET 部署模式 |
| 常驻内存、启动、功耗 | 需要测整个 WebView2 进程组 | 需要做同等功能原型再测，不能预设收益 |
| 后续跨平台可能性 | 可保留，但当前系统集成实际以 Windows 为主 | UI 绑定 Windows |

Tauri 在 Windows 使用 WebView2；其安装器支持下载引导程序或内嵌离线运行时。WinUI 的 Windows App SDK 也有框架依赖和自包含部署两类选择，不能把迁移理解为自动消除所有部署依赖。参考 [Tauri Windows 安装说明](https://v2.tauri.app/distribute/windows-installer/) 与 [Windows App SDK 部署说明](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/deploy-overview)。

WinUI 提供 Mica/Acrylic 系统背景，但系统材质与灵动岛所需的窗口轮廓、透明区域命中行为并不等价。官方仓库存在相关窗口透明兼容问题的历史记录；这说明需要原型验证，不能据此断言所有新版本都不支持透明窗口。参考 [系统背景文档](https://learn.microsoft.com/en-us/windows/apps/develop/ui/system-backdrops) 和 [WinUI 官方问题记录](https://github.com/microsoft/microsoft-ui-xaml/issues/8469)。

**以下条件出现时，才值得投入 WinUI 原型：**

- 产品明确只支持 Windows，且标准原生控件、系统无障碍、主题与系统材质成为主要需求。
- WebView2 被目标部署环境禁止，或成为已复现的兼容性障碍。
- 实测常驻内存、冷启动或功耗超出产品预算，修复日志与动画开销后仍达不到要求。
- 后续维护者明确以 C#/.NET 为主要技术栈，并愿意承担 UI 重写和数据兼容成本。

原型应复现最小岛、展开日志、设置、托盘、失焦、多屏和不同 DPI。比较总进程组私有内存、隐藏待机 CPU、冷启动至可交互时间、持续日志下的响应与稳定性。现阶段未进行这些测量，不给出未经测量的性能倍数或内存数字。

**新版右键菜单是独立工作项。** 当前 registry.rs 注册静态 Shell verbs，README 也说明 Windows 11 中可能进入“显示更多选项”。现代菜单需要 IExplorerCommand 与应用身份注册，可通过原生 COM DLL 和包/稀疏包配合现有程序实现。UI 不必迁移 WinUI。参考 [Microsoft 官方集成指南](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/integrate-packaged-app-with-file-explorer)。

## 3. 后端是否需要更换

**保留 Rust，重构执行核心。** Rust 已能调用进程、注册表、窗口、托盘和文件系统，更换 Python、Node 或 C# 不会自然消除当前缺陷。新增 FastAPI、HTTP 服务、常驻 Windows Service 也没有现有需求依据。

建议职责划分：

```text
React：展示、输入、动画、订阅任务快照
  ↓ 类型化命令 / 事件
Tauri 适配层：参数校验、窗口、托盘、IPC
  ↓
Rust Core：TaskManager、ScriptCatalog、RuntimeResolver、ConfigStore
  ↓
Windows 适配层：Job Object、Shell、注册表、目录与文件操作
```

首先保持单个应用进程，用模块或 workspace crate 明确边界。runner.rs 当前直接接收 tauri::Window 并发送事件，应改成与 UI 无关的事件输出接口。将来需要独立 CLI 或换 UI 时，再复用核心。没有必要现在增加独立后台进程、网络端口或 C# + Rust FFI 的维护成本。

任务应由 Rust TaskManager 分配 job_id、接收请求、执行串行/受控并发、记录状态并处理取消和超时；React 读取快照并订阅增量事件。启动恢复时把中断任务标记为 interrupted，不应自动重跑可能修改用户文件的脚本。

当前 JSON 可继续使用。先加入 schema_version、写入串行化、临时文件原子替换、损坏备份和显式迁移。只有运行历史检索、持久任务恢复和事务需求明显增长时，再考虑 SQLite。

外部 Python/Node/JDK/GCC 暂不统一打包进应用。应增加环境发现、版本检测、可执行验证及清晰的失败诊断。后续按脚本配置解释器/虚拟环境、参数数组、工作目录、环境变量和超时。Windows 自动化若需要 PowerShell，可作为新增运行器；先确认产品需求再扩充。

## 4. 发布前发现的问题

下列问题来自代码审查；除验证结果一节明确说明外，没有通过运行应用或改动系统注册表复现。P1 表示下一次公开发布前优先解决，P2 表示紧接着完善。

| 优先级 | 问题与证据 | 影响与建议 |
| --- | --- | --- |
| P1 | App.tsx:69、347、884 管理实际执行队列；startup.rs 只是待前端领取的启动请求队列 | UI 生命周期承担业务调度；崩溃/重载会丢失前端排队状态。将调度、任务 ID、结果和快照移入 Rust |
| P1 | runner.rs:43、72 只记录 PID 并 TerminateProcess；没有任务取消、超时或 Job Object | 孙进程可能残留；异常长任务阻塞后续队列。用 Job Object 管理进程树并定义退出、取消策略 |
| P1 | runner.rs:271 先检查总长度再追加整行；316 使用无界 channel；321、329 使用 UTF-8 lines() | 1 MiB 仅限制结果副本且可能被超长行突破；无换行输出、洪水日志或非 UTF-8 输出仍有内存/丢日志风险。改为有界字节块、明确解码和分批事件 |
| P1 | runner.rs:372 的编辑入口调用 shell.rs:11 的 open verb | “编辑”取决于系统文件关联；.py 等类型可能被执行。配置编辑器或使用明确编辑策略与回退，避免使用 open 代表 edit |
| P1 | config.rs:112、190 和 catalog.rs:120 直接覆盖 JSON；catalog.rs:128 吞掉解析错误后重建并保存 | 写入中断可能损坏配置；损坏目录配置会被静默重建并丢失自定义标签。改为原子写入、备份及可见错误 |
| P1 | paths.rs:89 优先读取 EXE 旁的指针，136 的镜像写入/删除失败被忽略 | 安装目录中的旧指针若可读但不可修改，会覆盖用户新设置。使用单一可信指针；便携模式需显式定义 |
| P1 | paths.rs:184、218 递归复制缺少路径重叠/重解析点约束 | 选择旧 scripts 或 logs 内的目录作为新根时可能递归复制自身；目录别名也会绕过字符串相等判断。规范化路径并禁止危险重叠，定义链接处理规则 |
| P1 | tauri.conf.json 的 csp 为 null；build.rs 没有为应用自定义命令声明权限边界 | 脚本执行属于强本机能力，应补 CSP、命令参数校验和窗口权限。当前未发现直接渲染脚本输出 HTML 的实现，不能据此声称已存在 XSS 利用 |
| P1 | registry.rs:122 先删全部菜单再创建；commands.rs:340 依次修改启动项、菜单、配置 | 任一步失败可能留下部分状态，界面配置与注册表不同步。预校验、检查返回值并补偿回滚；卸载时清理所属菜单与启动项 |
| P2 | registry.rs:29、33 删除通用名字 app 和 omniisle-tauri 的启动项 | 清理历史项前应核对其命令路径确属本应用，避免按通用键名删除其他应用的启动项 |
| P2 | runner.rs 未给执行命令明确设置工作目录；Python 未设置 -u/无缓冲 | 不同启动入口下相对路径行为不稳定，输出可能延迟。显式配置工作目录并保证 Python 流式输出 |
| P2 | ScriptMenuItem 只有 label/script，目录同步扫描所有文件；CUSTOM 环境名没有执行分支 | UI 可以出现无法运行的文件/配置。限制支持类型；引入结构化运行配置和稳定脚本 ID |
| P2 | commands.rs 的目录迁移、文件选择和多数配置操作为同步命令 | 大目录复制会占用同步命令执行路径。迁移用后台任务并返回进度；原生对话框按线程要求处理 |
| P2 | commands.rs 切换数据根后，App.tsx:647 仅更新目录输入 | 若目标已有不同 catalog/env 配置，界面仍可能显示旧根内容；迁移期间还可能有新请求。切换时协调执行状态，成功后刷新全部配置和菜单 |
| P2 | script-log 没有 job_id，stdout/stderr 仅流向 UI/返回值；日志 UI 只保留 180 项 | 运行历史不足以定位用户问题。每任务写入有大小/保留限制的日志，关联开始、结束、退出码和环境 |
| P2 | App.tsx 多个 effect 异步注册监听，清理时注册可能尚未完成 | StrictMode 或卸载竞态下有遗留监听风险。封装具有 disposed 标记的订阅 hook 并验证只注册一次 |
| P2 | java.rs 使用文本行猜测 package 与主类 | 多类、注释、特殊格式可能识别错误。明确只支持简单单文件 Java，或让脚本配置指定 main class |

Job Object 可以将进程组作为整体管理，默认情况下关联进程新建的子进程也会进入 job，但需要考虑 breakaway 等行为；它不等于脚本安全沙箱。参考 [Microsoft Job Objects](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects)。

Tauri 的 CSP 需显式设置；应用自定义命令默认暴露规则也不同于仅列出插件权限。参考 [CSP 文档](https://v2.tauri.app/security/csp/) 和 [Capabilities 文档](https://v2.tauri.app/security/capabilities/)。

ShellExecute 的 open 与 edit 是不同操作，需结合文件类型注册的 verb 处理。参考 [Microsoft ShellExecute 文档](https://learn.microsoft.com/en-us/windows/win32/shell/launch)。

## 5. 重新发布还缺什么

- 发布先固定 Windows x64 和明确支持的系统范围。ARM64 后续有需求再单独构建验证。
- 固定 Node/Rust 构建工具链并使用 npm ci、Cargo.lock。Cargo.toml 声明 rust-version=1.77.2，但本次仅在 Rust 1.94.0 下验证，不能宣称最低版本已验证。
- 添加 Windows CI：前端构建、lint、Rust 测试、Release 构建，以及安装包产物与校验和。
- 三个已有 release 文件均为 NotSigned。重新发布要规划 Authenticode 签名；签名也不保证立即建立 SmartScreen 信誉。
- 明确安装、升级、卸载、保留用户脚本和迁移失败时的行为。仓库没有看到对应安装器钩子，需通过实际安装测试确认清理效果。
- 当前多个位置维护 0.1.0。统一应用、安装包、Rust/JS 和 UI 版本；若旧版已对外发布，应给新版新的版本号。
- 初次发布可以先用手动更新。若增加 Tauri updater，须一起设计更新元数据托管、更新签名密钥与失败处理；更新包签名与 Windows Authenticode 是不同环节。[Tauri updater 文档](https://v2.tauri.app/plugin/updater/)
- 用干净环境验证没有开发者路径、没有 Python/Node/JDK/GCC、没有网络时的安装和诊断行为。
- 右键需覆盖文件、文件夹、目录空白处、桌面空白处、中文/空格/特殊字符路径及连续触发。多选应作为显式产品能力设计，当前单 target_path 不代表可靠支持批量选择。
- Windows UI 验收覆盖多屏、混合 DPI、显示器变化、任务栏位置、焦点与透明区域点击命中，以及减少动画/键盘操作。

## 6. 已完成的验证与边界

| 检查 | 结果 |
| --- | --- |
| npm run build | 通过，TypeScript + Vite 生产构建；主 JS 约 360 kB，gzip 约 113 kB |
| npm run lint | 通过 |
| cargo test --locked | 24 项通过 |
| cargo check --release --locked | 通过；这是 Release 编译检查，不等于安装包完整构建 |
| npm audit、按 lockfile 复核 | 34 项受影响依赖条目：18 high、15 moderate、1 low；包含传递依赖传播，不能当作 34 个独立漏洞 |
| npm audit --omit=dev | 0 项；本次报告条目落在开发依赖范围，仍应维护构建与开发环境依赖 |
| release/ 中 EXE、setup EXE、MSI 的 Authenticode 状态 | 三个均为 NotSigned；这些旧产物不能证明包含当前工作区修改 |

依赖审计是查询时点的 npm 结果，不是完整安全审计；本次没有进行 RustSec 审计。未启动桌面应用、运行用户脚本、安装/卸载程序、改注册表、测运行资源或验证更新。24 项测试主要覆盖解析、路径复制等辅助函数，没有覆盖真实进程树、持续日志、UI 调度和安装升级链路。

## 7. 建议执行顺序

1. **固定当前基线。** 核对未跟踪模块全部纳入版本管理，记录旧版本真实配置与脚本样本，建立 CI 和可重复构建；按告警适用性维护依赖，避免盲目强制升级。
2. **修复发布风险。** 编辑入口、数据路径和迁移保护、配置原子写与损坏恢复、输出边界、进程树退出、系统集成失败处理。
3. **提取执行核心。** 后端拥有任务状态、任务 ID、队列、取消/超时和日志；UI 只展示快照与事件。首版仍可串行执行，不必引入复杂调度框架。
4. **完善使用流程。** 环境检测、结构化脚本运行配置、目标目录切换后同步 UI；将 App.tsx 按任务、窗口、脚本管理、环境设置职责拆分。
5. **验证并发布测试版。** 干净机器安装、旧数据升级、卸载清理、多屏 DPI、连续右键、长运行/洪水日志场景通过后，生成新版本签名包。
6. **按产品目标增量投入。** 新版 Windows 11 菜单、PowerShell、运行历史、ARM64、自动更新分别立项。只有需求或实测表明现有 UI 存在实质障碍时，再做 WinUI 原型。

对 AI 重构的约束应写成明确的行为契约：保留旧数据兼容、每次只改变一个职责边界、记录失败行为、以关键用户路径验收。跨 UI 框架与后端语言的同时重写，会扩大需要重新验证的范围，目前看没有相应收益证据。
