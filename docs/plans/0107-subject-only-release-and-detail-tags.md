# 0107 — 主体分类兼容与 COCO 细分标签

## 目标

为本地 PicoDet 主体分析增加猫、狗、自行车和花盆植物标签，保留动物、车辆、植物及单人/多人分类。支持用户明确触发的分析逐步补齐细分结果；升级后继续读取已有主体标签，不在启动时清空数据或强制重分析。

## 范围与假设

- 使用已随应用打包的 PicoDet-S COCO 模型和 `coco80.txt`，不增加模型、依赖或联网流程。
- COCO 类别按资源文件零基索引：bicycle=1、cat=15、dog=16、potted plant=58；通用检测阈值维持 0.40，人物阈值维持 0.45。
- PicoDet model version and SHA-256 remain `onnx-2026-08-10` and `09fc88131be8ad224f13739a5cf8fc838600d76a77539af7f0400fa90506c5f3`.
- 输出版本更新到 subject analysis v4 / taxonomy v5；仍接受旧 v3 / taxonomy v4 的缓存记录。查询只对源 fingerprint 匹配的标签做投影。
- 新分析沿用当前应用拥有的有界缩略图输入，不读取个人照片或原图像素。

## 实施

- 扩展 Rust 主体目录、COCO 检测聚合、标签规范化、过滤与分组查询。
- 读路径接受旧、新主体版本对；成功保存新分析结果时，按现有事务语义替换该资产的旧主体结果。旧记录不会因启动、查询或版本更新而清空。
- 增加合成检测与 SQLite 覆盖，验证类别映射、阈值边界、旧结果兼容、当前 fingerprint 限制及空结果替换。
- 更新用户可见功能说明。

## 验收

- synthetic detector tests 覆盖 bicycle/cat/dog/potted plant、宽类保留及 person 标签不变。
- synthetic SQLite tests 覆盖旧 v3/v4 主体缓存在详情、列表、筛选和分组中的可读性，以及显式保存新版本后旧阳性标签不残留。
- 运行定向 Rust 测试、Rust 静态检查和 `git diff --check`；不访问个人图库，不清理图库，不执行安装或重分析。

## 实施记录

- Added COCO classes `cat`, `dog`, `bicycle`, and `potted_plant` with the existing 0.40 object threshold; bicycle also contributes to the existing `vehicle` group, and potted plant continues to contribute to `plant`. Person-count labels and thresholds are unchanged.
- Wrote current analysis v4 / taxonomy v5 while allowing the exact prior v3 / v4 pair in subject detail, list, filter, and group queries. A successful per-asset write removes only those two compatible PicoDet profiles in the same transaction; a failed write leaves the legacy cache readable. No startup migration or clear was added.
- Targeted tests passed: bundled COCO-index aggregation, old-cache read/filter/list/group followed by successful empty-result replacement, and subject canonicalization. `cargo fmt --all` completed. No personal photos were accessed.
- Existing library reanalysis remains a joint scene-and-subject job, so candidates missing the new subject profile also run SigLIP. A per-image rerun is available. No task-worker separation was added in this change.
- Full Rust suite and release packaging remain the root task's verification; no install or library reanalysis was performed here.
