# 0105 严格颜色相似匹配

状态：完成

## 目标

修正颜色相似搜索将黑白照片排在青绿彩色参考之前的问题。颜色相似搜索只返回颜色足够接近的有效缓存候选；有效但不匹配的候选不计入 `omittedCount`。

## 范围与假设

- 只调整 `workflow.rs` 的已缓存 OKLab 覆盖色盘搜索及相似面板空结果提示；不读取原图或缩略图，不触发重分析，不改变缓存版本和旧视觉相似 API。
- 按每个色块的原始 OKLab 色度 `C` 判定可辨颜色，门槛为现有 `MIN_ACCENT_CHROMA` 的一半（0.0175）。这是严格匹配的产品默认值，不是概率、校准结果或对原分类的修改。
- 双方彩色面积均不超过 10% 时视为中性，只允许中性参考与中性候选匹配。彩色照片只在色相差不超过 29°的配色区域进行面积守恒最大流匹配，已匹配面积至少达到双方彩色面积较大者的 75% 才可返回。
- 匹配阈值只决定是否入选；已有颜色接近分数继续用于入选结果排序。`candidateCount` 仍为当前图库范围内除参考图外仍存在的图片总数，`omittedCount` 仍只计无效缓存，`truncated` 只按门控通过的结果判断。

## 验收与验证

- 合成色盘覆盖低饱和青绿、暖肤色、中性比例、亮度变化、红绿蓝异色和面积守恒；使用 test-data 合成数据库验证被拒候选不进入列表且不计入 omitted。
- 前端验证有效特征全被颜色门控拒绝时显示“没有颜色足够接近的照片”，缺少/无效缓存的原有提示保持不变。
- 运行相关 Vitest、Rust 定向测试、TypeScript typecheck、desktop `cargo check`、前端 build 与不启动用户图库的桌面构建。
- 不进行真实照片人工评分或全模型评测；记录任何环境导致的未完成检查。

## 完成记录

- Rust gate 合成回归 3/3、缓存数据库集成回归 1/1 通过；数据库用例确认有效但不匹配的反色候选不进入结果、不增加 `omittedCount`，而第二张通过门控的候选仍使 limit=1 响应标记 `truncated`。
- 相似面板 Vitest 5/5、TypeScript typecheck、`cargo check --manifest-path src-tauri/Cargo.toml --features desktop`、`rustfmt --edition 2024 --check src-tauri/src/workflow.rs`、`git diff --check`、前端 build 和 manual 配置的 Tauri debug no-bundle build 通过。
- Vitest 默认系统临时目录曾遇到 Windows rename EPERM；将 TEMP/TMP/TMPDIR 指向 `test-data/similarity-ui-vitest-temp` 后通过。Cargo 只报告增量缓存硬链接失败并改为复制。
- 未运行全前端或全 Rust 套件，未用真实照片做人工色彩校准，也未启动桌面应用。
