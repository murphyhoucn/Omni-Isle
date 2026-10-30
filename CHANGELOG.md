# Changelog / 更新日志

## [0.1.1] - 2026-10-30

### 修复

- 调整 Tauri 桌面悬浮岛的阴影与透明图层，移除大范围外阴影和展开面板的重复背景模糊，减少透明窗口边界的矩形框体。
- 统一收起态、展开态的圆角与裁切轮廓；修正顶部按钮焦点框、装饰图层圆角与窄窗口宽度约束。
- 固定日志滚动条宽度，移除多余箭头，避免悬停时挤压日志内容。
- 启动请求改为 FIFO 队列，前端循环领取，避免快速连续右键触发时单槽覆盖请求。
- 数据目录迁移包含脚本、脚本目录配置和环境配置；关键数据复制失败时放弃切换，日志按尽力方式复制。
- 目录与链接通过 Windows Shell API 打开，避免经由 cmd 拼接命令。

### 维护

- 将 Rust 入口拆分为命令、执行、配置、路径、菜单、日志、窗口等模块；提取前端 API 类型封装与面板组件。
- 增加输出结果副本大小限制、退出时终止直接子进程的处理，以及临时文件和日志清理。
- 增加解析、脚本模板、运行环境与数据迁移相关 Rust 单元测试。
- 扩展右键菜单安装工具，支持目录空白处与桌面空白处。
- 清理开发配置中的个人路径和模板资源，更新版本、使用文档和项目评估文档。

安装、升级与已知限制见 [v0.1.1 发布说明](docs/releases/v0.1.1.md)。

### English summary

- Cleaned up desktop island shadows, rounded clipping, focus outlines and log scrollbars.
- Refactored the Rust backend and React panels; queued forwarded startup requests and strengthened data-directory migration.
- Added targeted Rust tests, output capture limits and direct-child cleanup on exit.
- Updated configuration defaults, Windows context-menu support and release documentation.

## [0.1.0] - 2026-03-18

- 首次 GitHub Release：Windows 右键触发脚本、悬浮岛状态面板与安装包。
- Initial GitHub release with Windows context-menu script execution, a floating status panel and installers.

[0.1.1]: https://github.com/murphyhoucn/omni-isle/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/murphyhoucn/omni-isle/releases/tag/v0.1.0
