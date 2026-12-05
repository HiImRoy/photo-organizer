# 0090 — 2026 照片标注素材扩充

- 状态：已完成，新增 246 张独立素材待人工标注；不代表校准完成。
- 目标：建立最多 300 张的全新 active8 多选标注批次；去重后至少 200 张即可按实际数量交付。

## 来源、筛选与隔离

素材仅来自用户先前授权的 `[本机源目录已省略]

257 个候选均可用：233 张新建 bounded owned thumbnail，24 张复用已存在的 owned cache；其源文件处理前后 size/mtime 相同。基于旧批次指纹锚点，2 个候选触及旧组而排除；新候选内部再移除 9 个同组冗余项，最终选择 246 个独立组、每组一张。最终样本不触及旧组选组，且无 holdout。月分布为 1 月 110、2 月 53、3 月 12、4 月 14、5 月 11、6 月 13、8 月 22、9 月 1、10 月 10 张。

## 批次与验证

批次目录为 `test-data/topic-calibration-2026-10-23-recent/`，数据集 ID 为 `photo-topic-calibration-2026-10-23-recent-v1`，storage key 独立，匿名 ID 为 `r0001`–`r0246`。沿用 schema 3 active8 多选、`unknown` 独占及仅人像记录人数。246 张均以 ≤640 owned JPEG 输出；manifest 的字节 SHA、JPEG 尺寸头、公开 ID/路径和 HTML 注入数量均核对通过。初始标注全为 pending，无 review 标记。入口与简要使用说明见该批次 README；JSON 导出名为 `photo-topic-calibration-2026-10-23-recent-v1-labels.json`。旧 80/200 标注批次、旧 80 张 holdout、既有 evaluation run、进度、ID、manifest、组和 split 均未改。

- UI N=300/N=240 jsdom 定向测试、公开 HTML inline JS 语法及格式检查通过；最终生成 HTML SHA 为 `8d6334a5313d17302207298103afd5524ef36d3bf32c4972009edc7b8032e619`。
- source 合成 fixture QA 11/11、Python `py_compile` 通过；helper 离线 Rust 测试 6/6、build、fmt 检查通过。
- 首次生成时模板已给 dataset ID 加引号，generator 又序列化引号，导致 inline JS 无效。保持模板约定并修正 raw-ID 注入后，仅重建 HTML/audit/hash；错误产物及运行证据保留在 ignored `private/repair-001`，未重新处理照片。测试过程中一次误用 HTML parser 检查 verifier，恢复正确 parser 后重跑通过，属于验证操作修正。
- 全流程未创建或传递完整源图像素缓冲；未访问桌面导出或用户数据库。真实浏览器视觉未做。未运行模型推理、校准、全项目构建或测试；生产模型/标签/阈值/筛选/数据库未变。

## 后续标注

进入 `public/index.html` 开始标注，JSON 可导出并导入恢复，CSV 仅导出。题材覆盖需在标注完成后按独立组统计；本批不预设动物、交通等类别已补足，也不能据此宣称校准完成。原图不作为开发测试输入；行为测试仅使用工作区合成 fixture。
