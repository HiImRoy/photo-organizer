# 0087 — 增补题材校准素材

- 状态：素材准备完成：280 张（200 calibration、80 holdout）；fixture 检查通过；浏览器视觉未验证
- 日期：2026-10-23
- 更新（2026-10-23）：素材生成时的标注模板为 schema 2 / 九题材基线；现按 0088 将两个离线标注器升级为 schema 3 / active 八类。照片、manifest、split 和分组不变。

## 目标与边界

从用户明确授权的已处理照片根目录 `[本机源目录已省略]

原 120 张、已有标注及其 calibration/holdout 分组完全不动。新素材放入独立且 Git ignored 的 `test-data/topic-calibration-2026-10-23-extra/`，与旧集跨集检查 SHA 和 dHash 近重复组以避免泄漏，并用固定 seed 分组。目标为 200 张 calibration 与 80 张 holdout；若源素材或独立组不足，诚实缩减并记录实际数量，不为凑数重复抽样。

## 素材与隐私规则

- 只消费应用自有缓存，或经验证的受限 decoder 所产尺寸不超过 640 的缩略图；绝不创建完整原图像素缓冲区。生成流程不得把原图路径交给推理或特征提取。
- 新集使用 schema 2 多选标注 UI，配置新的 `datasetId` 和 `storageKey`，按实际样本数动态导航与计数。不得改变旧集的 dataset/storage key。多标签真值可重叠，`unknown` 独占；保留 pending/uncertain 不作为真值及 `minimum_samples_per_class=8` 的逐题材、逐 split 独立组正负例门槛。
- 私有源映射、私有路径和标注状态置于 ignored 区域；公开标注入口匿名展示样本，不含源路径、原文件名或映射。
- 用测试自有 fixture 验证有界解码最多生成 640 尺寸缩略图、高分辨率输入不生成完整源像素缓冲区、Unicode 路径可用、既有输出不被覆盖；生成脚本用 fixture 检查固定 seed 和组隔离。jsdom 验证动态样本数、多选交互及状态恢复，并确认旧/新 dataset 混批 JSON 被拒绝且导入状态不变。

## 源审计与生成路径（2026-10-23）

- 只读盘点发现根目录约有 5,947 个文件、约 60.2 GB；其中 5,909 张受支持照片（5,860 JPEG/JPG、49 PNG），其余为视频或其它非图像文件。未见离线、重新解析或召回类文件。文档不记录任何私有文件名。
- 当前验收数据库只读查询未找到该根目录覆盖，无法复用已有应用缓存。因此在新 ignored 数据集目录内实现 standalone 本地 Rust helper，依赖项目已有库且 `default-features=false`；通过 `load_oriented_bounded_image(..., 640)` 和 `write_owned_thumbnail_once` 生成应用 owned thumbnails。无需生产依赖、架构或启动配置变更。
- 初始只读快照记录 5,909 张受支持照片；生成脚本实际枚举 5,892 张可用项，另 17 张阻塞/不可用项未送入 helper。这是不同阶段统计，不应混为同一个可用数。固定 seed 选出 600 个候选并生成 600 张有界 owned cache 缩略图；这 600 个源文件的 size/mtime 准备前后相同。
- 用旧 120 张选择组的 124 个成员做跨集分组，排除触及旧组的 20 个候选连通组件；余下 569 个独立新近重复组中每组取一个代表，最终选 280 张（200 calibration、80 holdout），split 无交叉。图片输出为不超过 640 的 JPEG。
- 私有 `private/complete-group-map.csv` 保存全部 600 个候选缓存成员关系，供未来扩批；provenance 记录实际运行的 generator 和 manifest SHA。修订生成脚本不会重新抽取或覆盖已生成数据。

## 实施分工与执行顺序（2026-10-23）

- 本地 helper、模板、验证代码和 QA 样例由一项工作负责；`prepare.py`、生成 README、public/private 目录、holdout 与 manifest 由另一项工作负责，文件范围不重叠。
- helper 与 schema 2 动态标注器的合成 fixture 验证已通过：helper `cargo test --offline` 6/6，`cargo build --offline`、`cargo fmt --check` 通过；N=200 模板的 jsdom 验证覆盖多选/unknown/人像人数、v1 JSON 与 localStorage 迁移、v1/v2 原子校验、重复/非法 ID 和标签、JSON 往返、CSV 转义及 storage 拒绝时导出。用户源处理使用正常素材准备流程，不用于这些测试。
- 生成脚本纯合成测试 `qa/verify_prepare.py` 3/3 通过，导入 `prepare` 模块但不运行素材准备入口；覆盖 SHA+dHash 传递连通、候选碰到旧 selected group 任一成员时整组排除、每个新连通组只取一个代表，以及 split 不交叉。该验证未访问用户 source、缓存或数据库。
- 额外静态复核通过：public HTML 的 datasetId 与生成配置一致，200 个唯一匿名 e-ID 路径逐项对应 200 行 public manifest，holdout 不进入 public 样本；静态 AST 检查确认 source pixels 只经 bounded helper，Pillow 只读 owned 的 ≤640 cache。此次复核未读取图片内容、私有映射、用户 source 或数据库，也未运行素材准备入口。
- QA 静态页位于独立 `qa/`，使用独立 datasetId、200 个匿名 dummy ID 和 data SVG；没有真实照片。CSS 经去空白比较后布局声明与旧模板一致；未完成真实浏览器视觉验收，CUA 的 `fil[本机源目录已省略]
- helper/标注器的 fixture 验证在源候选提取前通过；生成器 SHA+dHash 分组选样 fixture 测试在候选提取期间并行通过、在最终分组筛选前完成。用户照片不作为任何测试输入。
- 最终记录只陈述实现、样本统计、实际通过与未通过的检查；不写内部协作过程或临时编译诊断。

## 验收记录

- 新数据集入口为 `test-data/topic-calibration-2026-10-23-extra/public/index.html`，共 280 张：200 calibration、80 holdout。schema 2 JSON 含 200 条空 pending 标注；public manifest 200 行与 200 个唯一匿名 e-ID 路径匹配，holdout 不加载到 public UI。新 `datasetId` 和 `storageKey` 独立于旧集。
- 新旧集按 SHA/dHash 分组隔离；旧集选择组映射用 124 个成员做跨集排除，排除 20 个碰到旧组的候选组件；剩余 569 个独立新组取 280 组，每组 1 张，split 无交叉。600 个候选成员的完整映射只存于 ignored private 区域。新 280 张 JPEG、hash、split、匿名 ID 和空 pending 标注均已核验。
- 源图与旧批次没有写入操作；600 个被处理源文件的 size/mtime 前后相同。旧批次 120 张输出 JPEG 的 SHA-256 均与旧 manifest 的 `jpeg_sha256` 匹配（120/120）；此项只读取输出 JPEG 字节，未解码或访问原始照片。输出为 ≤640 JPEG；静态 AST 检查确认源像素通过 bounded helper，Pillow 只读 owned ≤640 cache。
- helper、N=200 标注器和生成脚本使用测试自有 fixture：Rust helper 6/6，offline build 与 fmt 通过；jsdom 定向用例通过；`qa/verify_prepare.py` 3/3；public 静态 manifest/ID 与 holdout 隔离检查通过。素材目录全部 Git ignored，README 为白名单内容。
- 未做真实浏览器视觉检查；CUA 的 `fil[本机源目录已省略]
