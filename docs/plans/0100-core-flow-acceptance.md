# 0100 — 核心图库与安全复制流程验收

## 目标与假设

按 0083 的既定合同验收导入/分析终态刷新、完整查询计数与连续分页、显式选择和安全复制反馈。全选表示当前完整 query 的匹配资产，不表示导航到“全部照片”；筛选/来源/排序变化清空显式选择，继续加载页面保留选择。扫描或分析完成、取消、失败后立即刷新；不在每条中间进度上重载图库，以免打断连续分页。

## 实施范围

- 在图库提供“选择全部匹配”和“清除选择”入口；按现有分页 query API 收集完整 query 的 ID，全部页面成功后原子提交并去重。query/刷新代次变化、用户清空或手动改选会使在途请求失效；分页失败时保留原选择并反馈。
- 用定向前端用例验收总数/items、分页追加、筛选清空、选择范围及导出预览/任务取消状态；仅修复实际缺陷。
- 复用现有 Rust service scan→plan→preflight→copy、runner cancel 和 organization conflict 测试，均限定在 `test-data/` 或测试临时目录。
- 将本轮结论追加到 2026-10-23 交接；不碰题材/颜色算法、启动、依赖或缩略图处理边界。

## 验证

验证结果：前端全套 19 个文件 / 192 项通过；CopyExportWorkspace 与 CopyExportJobPanel 定向测试 11 项通过；全选、过期响应、终态刷新及保留旧选择定向测试 9 项通过。TypeScript typecheck、App/App.test ESLint、Prettier 与 Rustfmt 通过。既有 Rust service scan→plan→preflight→copy、runner cancel、organization conflict 测试各 1 项通过。桌面手动整链路、浅/深色窄窗口视觉检查、构建和全量 Rust 未运行；失败先单项隔离。
