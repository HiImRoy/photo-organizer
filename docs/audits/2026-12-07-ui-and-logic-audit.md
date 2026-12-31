# 前端设计与业务逻辑排查报告

日期：2026-12-07　范围：`src/`（前端）+ `src-tauri/src/`（业务逻辑）
方法：量化统计 + 逐文件阅读 + 交叉核对 `docs/ui-guidelines.md`、`docs/current-functionality.md`、`AGENTS.md`

---

## 结论摘要

设计层的核心问题不是"某个组件不好看"，而是**样式表里同时活着两套设计系统**：一套扁平的 `--surface-* / --panel-* / --control-*`，一套被规范明令禁止的新拟物 `--neu-*`（103 个 token、186 次引用、187 个 `linear-gradient(145deg,…)`、305 个非 `none` 阴影）。后续的"去装饰化"工作（0112/0114）是在旧规则之上**叠加 `!important` 补丁**完成的，而不是改源规则 —— 这正是"AI 味"的来源：能跑、局部正确、整体不一致。

业务逻辑层整体**架构是稳的**（单一过滤构造器、缩略图唯一输入、导出安全、缓存清理包含性校验都做对了），主要问题集中在**大图库下的性能路径**与**一处脆弱的全选实现**。

---

## 一、视觉与设计系统

### 1.1 双设计系统并存（严重）

`docs/ui-guidelines.md:7` 明确要求：

> 扁平化桌面工作台是本阶段的整体视觉语言……**取消新拟物高光、内外双层阴影、渐变和大面积发光**。

实际实现：

| 指标                   | 数值                                                                      | 位置             |
| ---------------------- | ------------------------------------------------------------------------- | ---------------- |
| `--neu-*` token 定义   | **103 个**                                                                | `src/styles.css` |
| `--neu-*` 引用         | **186 次**                                                                | 同上             |
| `gradient(`            | **187 处**（多为 `linear-gradient(145deg, …)`，新拟物特征角度）           | 同上             |
| `box-shadow` 非 `none` | **305 处**（`--neu-shadow-*`、`--shadow-pressed`、`--shadow-control` 等） | 同上             |
| 浅色主题覆盖           | `.theme-light` 156 个块，仅覆盖 **51/103** 个 `--neu-*`                   | 同上             |
| 深色硬编码渐变         | **78 处** `linear-gradient(145deg, #2xxxxx…)`                             | 同上             |

影响：界面同时出现扁平面板与带高光/双阴影的"凸起卡片"；浅色主题下 78 处深色硬编码渐变会直接露出深色块。规范与实现互相矛盾，后续任何主题调整都会踩雷。

### 1.2 字号过小且没有字阶（严重）

`font-size` 共 433 处，取值分散在 8/9/10/11/12/13/14/15/16/17/18/20px：

- **9px × 130 处、10px × 115 处、8px × 42 处**（合计 287 处，占 66%）
- 关键控件用的是 8–9px：`.content-toolbar button`（884）、`.icon-button`（1911）、`.selection-count`（878）、`.group-toggle`（867）、`.detail-path`（1423）、`.property-list dd`（1593）、`.asset-metrics`（1081）、`.asset-labels span`（1094）、`.classification-field-label`（1484）、`.scan-counts`（1936）
- 已确认**没有全局 zoom/scale 补偿**（全库只有 1 处 `transform: scaleX(-1)` 用于图标翻转）

Windows 100% DPI 下 9px ≈ 6.75pt，属于"能看清但很难受"的区间；这是最直接的可感知缺陷。

### 1.3 间距与圆角没有节奏（中等）

- 间距 Top：8px(116)、6px(87)、4px(72)、10px(66)、5px(66)、7px(58)、2px(54)、12px(49)、3px(44)、9px(40)、14px(27)、11px(15)、13px(7) —— 奇数值（3/5/7/9/11/13）大量存在，没有 4/8 栅格。
- 圆角：5px(24)、6px(21)、10px(18)、4px(17)、9px(15)、8px(13)、7px(13)、50%(19)、`0 !important`(34)；`--control-radius` 只用了 57 次。圆角既不统一也没分级。

### 1.4 660 个 `!important` + 选择器重复定义（严重，可维护性）

- `!important` **660 处**
- 同一选择器被重复定义：`.photo-app` ×10、`.workspace-shell` ×10、`.topbar` ×10、`.photo-app .content-toolbar-controls` ×10、`.panel-section` ×7、`.filter-chip` ×6、`.filmstrip button` ×6、`.right-panel` ×6
- `.asset-check` 在 911 / 3427 / 4239 三处被定义；`.asset-mark-toggle` 有 6 条规则但**组件里根本没这个类**
- 文件末尾是成片的覆盖补丁（每个属性都带 `!important`），例如把按钮"压平"：

```css
border: 1px solid var(--line-subtle) !important;
border-radius: var(--control-radius) !important;
background: var(--panel-inset) !important;
box-shadow: none !important;
transform: none !important;
```

结论：0112/0114 的"去装饰"是**在旧规则上叠补丁**，没有回改源规则。任何人改主题/圆角/间距都会同时踩到两套规则。

### 1.5 颜色硬编码 1505 处，主题漂移（中等）

903 个 hex + 602 个 rgb/rgba = **1505 处字面量颜色**，而 token 定义只有 374 个、`var()` 引用 1931 次。深浅主题的覆盖是逐块手写的（156 个 `.theme-light` 块），必然漏改 —— 1.1 里那 78 处深色渐变就是漏网之鱼。

### 1.6 断点碎片化（中等）

58 个 `@media`，12 种宽度断点：540/560/640/720/820/860/880/1040/1080/1100/1260px（外加 11 处 `prefers-reduced-motion`）。一个桌面优先应用有 12 个互不对齐的断点，等于没有响应式策略。

### 1.7 死 CSS：595 个类名中 91 个无引用（中等）

抽样：13 个 `settings-*`（`settings-form`、`settings-section`、`settings-side-nav-label`、`settings-shortcut-group`…）、8 个 `sidebar-source-*`、5 个 `filter-advanced-*`、`asset-mark-toggle`、`asset-metrics`、`asset-selection`、`color-filter`/`color-filter-list`、`date-filter`、`filter-row`、`pagination`、`panel-toggle`、`left-panel-footer`、`quick-marker`、`range-pair`、`similarity-actions`、`face-metrics`/`face-status-card`、`organization-empty-kicker`/`-steps`、`read-only-chip`。

说明：部分类名由动态拼接产生（如 `color-label-${id}`、`rating-${n}`），存在少量误报；但 `settings-*` 与 `sidebar-source-*` 这种整族消失的，明显是上一代 UI 的遗留。

### 1.8 卡片信息密度（中等）

`AssetCard.tsx` 每张卡片 **13 个可交互元素**：选择框、收藏、主按钮、5 个星级按钮、5 个色标按钮。

更关键的是显隐逻辑已被覆盖：

- `.asset-mark-controls { opacity: 0; pointer-events: none }`（0,1,0）
- `.asset-card-shell:hover .asset-mark-controls { opacity: 1 }`（0,3,0）—— 原设计是悬停显示
- `.asset-card-frame .asset-mark-controls { position: static; opacity: 1; pointer-events: auto }`（0,2,0）—— **后来居上，实际常驻显示**

结果：每张卡片底部常驻一行 5 星 + 5 色标（占约 28px 高度），网格视觉噪音大；而那条悬停规则变成了死规则。

---

## 二、"AI 味"的具体来源

1. **补丁式演进**：不修源规则，只加覆盖（660 `!important`、重复选择器、文件末尾覆盖块）。
2. **两代设计语言共存**：新拟物残留 + 扁平新规（1.1）。
3. **巨型文件**：`styles.css` 15,931 行 / 408 KB 单文件；`App.tsx` 5,306 行内含约 14 个组件；`db.rs` 15,609 行。
4. **控件语言不统一**：
   - 收藏用字符 `♥`/`♡`（`AssetCard.tsx:142`），其余全是 SVG 图标
   - 排序方向用字符 `↑`/`↓`（`App.tsx:3622`）
   - 批量修正栏用原生 `<select>`（`App.tsx:3669+`），同栏的颜色却用自定义 `ColorSwatches`
5. **原生弹窗**：图库信息用 `window.alert`（`App.tsx:3809-3813`），与自定义对话框体系不一致，且阻塞 UI 线程、无法复制路径。
6. **悬停规则写了又被覆盖**（1.8）：典型的"生成式迭代"痕迹。

**值得肯定**：UI 文案里没有"智能/一键/轻松/强大/为您"这类营销词，Emoji 也只用在了 ♥/♡、★/☆、✓ 上；动效很克制（仅 2 个 animation、1 个 keyframes）。这部分不 AI。

---

## 三、交互与信息架构

1. **顶栏过载**（`App.tsx:3408-3663`）：身份 + 统计 + 后台任务状态 + 最多 8 个选择操作按钮 + 视图切换/搜索/筛选/排序/颜色排序 + 模型状态/重试/分析，全部挤在 64px 高的同一条里；有选择时还会动态插入 8 个文本按钮，导致布局跳动。
2. **结果工具栏同样密集**（`App.tsx:3858-3962`）：摘要 + 人工标记筛选 + 选择全部匹配 + AI 搜索 + 找相似 + 分组下拉 + 分析状态条 + 单图选择开关。
3. **卡片可访问名称过窄**：主按钮 `aria-label={asset.fileName}`（`AssetCard.tsx:163`），屏幕阅读器听不到"源文件缺失/分析失败"和分类标签。
4. **筛选区概念重叠**：左侧"筛选"区同时有影调与颜色、内容属性（题材/主体/标签）、拍摄元数据六字段、日期；加上顶栏的搜索与结果工具栏的人工标记筛选，同一筛选动作有 3 个入口。

---

## 四、业务逻辑

### 4.1 「选择全部匹配」实现脆弱且昂贵（严重）

`App.tsx:2809-2877`：为了拿到全部 ID，按 `pageSize=500` **逐页请求完整资产页**（每页都是 `OFFSET + 全量 ORDER BY`），并要求：

- 每页返回的 `total` 与首页完全一致，否则报"查询结果在全选期间发生变化，请重试"
- 去重后 ID 数量必须**恰好等于** total

问题：

- 复杂度 O(N²·logN)：27,400 张 → 55 次请求，每次都对全量结果排序；10 万张 → 200 次。
- 扫描/语义分析在后台运行时会持续改变行集与排序键（亮度、主色、分类），**全选基本必然失败**。
- 后端没有"只取 ID"的轻量命令；`db.rs` 里最接近的是 `list_assets_for_query`（3863），它同样按页遍历完整行。

建议：新增 `query_asset_ids(query)`，在**单个事务快照**里 `SELECT a.id FROM assets a … WHERE … ORDER BY …` 一次返回，前端只拿 ID。

### 4.2 邻图导航每次全量排序（中等）

`db.rs:3800-3858`：

```sql
WITH positioned_assets AS (
  SELECT a.id, ROW_NUMBER() OVER (ORDER BY {ordering}, a.file_name COLLATE NOCASE ASC, a.id ASC) AS query_position
  FROM assets a LEFT JOIN tone_features … LEFT JOIN color_features … WHERE {where_sql}
)
SELECT neighbor.id FROM positioned_assets current
JOIN positioned_assets neighbor ON neighbor.query_position = current.query_position + ?
WHERE current.id = ?
```

每按一次 ←/→ 都对**整个筛选结果**做一次窗口排序 + 自连接。在虚拟网格支持的大图库场景下（正是 0113 的目标），单图预览翻页会明显卡顿。建议改为按当前排序键做 keyset 定位（`WHERE (sort_key, file_name, id) > (current…) ORDER BY … LIMIT 1`），或缓存当前位置序号。

### 4.3 选择态成员判断仍有多处 O(N)（中等）

网格已用 Set（`VirtualAssetGrid.tsx:146`、`GroupedAssetGrid.tsx:223`），但：

- 胶片栏逐项 `selectedAssetIds.includes(asset.id)`（`App.tsx:5075`、`5093`）—— 胶片栏约 120 项 × N
- 工作流面板逐项 `includes`（`WorkflowWorkspace.tsx:1666`）
- 上下文菜单（`assetContextMenu.ts:12`，每次打开一次，可接受）

全选 2.7 万张后，胶片栏每次渲染约 320 万次比较。

### 4.4 已确认没有问题的部分（避免误判）

| 项                 | 结论                                                        | 依据                                                                                                                         |
| ------------------ | ----------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| 过滤条件一致性     | **正确**                                                    | 单一 `asset_filter_sql`（`db.rs:6484`），列表 / 分组 / 邻图 / facet / 组织预览共用；`asset_group_ctes`（`db.rs:7016`）复用它 |
| 分组 JOIN 缺失风险 | **无**                                                      | 分组/邻图/列表都硬编码 `LEFT JOIN tone_features / color_features`，是 `asset_filter_joins` 的超集                            |
| 缩略图唯一输入     | **成立**                                                    | `imaging.rs:199` `if !is_analysis_thumbnail_path(path)` + `db.rs` 的 `analysis_path` 来自 `thumbnail_path`                   |
| 复制导出不覆盖     | **成立**                                                    | `export_file_safety.rs`（1674 行）含符号链接/重解析点/目标已存在处理                                                         |
| 缓存清理越界       | **成立**                                                    | `ipc.rs:2591-2618` `private_app_cache_root` + `canonicalize` + `starts_with` 包含性校验                                      |
| 预览读取越界       | **成立**                                                    | `ipc.rs:2466-2469` 先 `canonicalize` 再 `starts_with(&root)`                                                                 |
| 语义任务并发       | **成立**                                                    | 0108 已按候选资产交集判冲突；`persist_semantic_progress_and_emit` 先落库后发事件，顺序正确                                   |
| 小问题             | 分组 CTE 无条件 JOIN 两张特征表（即使不需要），轻微性能损耗 |

---

## 五、建议修复顺序

**P0（用户可直接感知）**

1. 落地扁平设计系统：删除 103 个 `--neu-*` token、187 处渐变、305 处非 `none` 阴影，补齐浅色覆盖。
2. 建立字阶并设下限：正文/控件 ≥ 11–12px，淘汰 8/9px（287 处）。
3. 卡片标记控件恢复"悬停/键盘聚焦才显示"，删除被覆盖的死规则。

**P1（结构与性能）**

4. 拆 `styles.css`：按域/组件拆分，清理 91 个死类与 660 个 `!important` 补丁层。
5. 新增 `query_asset_ids` 快照命令，替换分页全选。
6. 邻图导航改 keyset 定位。
7. 胶片栏/工作流面板改用 Set 判成员。

**P2（一致性与细节）**

8. 图标语言统一（♥/♡、↑/↓ 换 SVG）；批量修正栏改用与颜色一致的自定义下拉；`window.alert` 换成应用内对话框。
9. 拆分 `App.tsx`（5,306 行 / 14 个组件）。
10. 卡片 `aria-label` 补上状态与分类信息。
