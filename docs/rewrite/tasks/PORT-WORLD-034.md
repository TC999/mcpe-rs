---
id: PORT-WORLD-034
title: Mob 动画与视觉向量（tick 动画/rotlerp/lookAt/attackAnim/getViewVector/armor absorb，L1）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity/anim.rs
  - crates/mc-world/tests/golden_mob_anim.rs
depends_on: [PORT-WORLD-033]
equivalence: L1
estimate: 1.5d
---

## 1. 目标

移植 `Mob` 的动画与视觉向量纯计算：tick 动画（arrowCount 衰减/lSteps lerp/animStep/yBodyRot/
behind 判定/rotO ±360 归一化）、rotlerp（±180 归一 + max 钳）、lookAt（atan2 目标角）、
updateWalkAnim（wst 钳 1、×0.4 平滑）、swing/updateAttackAnim/getAttackAnim（SWING_DURATION=8）、
getPos/getViewVector（插值朝向向量）、checkDespawn（96²/32²）、getDamageAfterArmorAbsorb
（25-armorValue + dmgSpill 余数）、jumpFromGround（0.42）。

travel 的 move 碰撞集成与 aiStep 的 entity 推挤依赖 Level 实体列表，属 035 卡。

## 2. 行为规格（Spec）

### 2.1 tick 动画段（源 Mob.cpp:270-376）

| 项 | 语义 |
|---|---|
| arrowCount | >0 时 removeArrowTime<=0 → =60；--；<=0 → arrowCount-- |
| lSteps lerp | >0：xt=x+(lx-x)/lSteps 等；yrd 归一 ±180；yRot += yrd/lSteps；xRot += (lxr-xRot)/lSteps；lSteps--；setPos+setRot |
| sideDist | sqrt(xd²+zd²)，xd=x-xo/z=z-zo |
| run 平滑 | sideDist<=0.05 → tRun=0；else tRun=1、walkSpeed=sideDist*3、yBodyRotT=atan2(zd,xd)*RADDEG-90；attackAnim>0 → yBodyRotT=yRot；!onGround → tRun=0；run += (tRun-run)*0.3 |
| yBodyRot | yBodyRotD=T-yBodyRot 归一 ±180；yBodyRot += D*0.3 |
| headDiff 钳 | headDiff=yRot-yBodyRot 归一 ±180；behind=**<-90 或 >=90**；钳 ±75；yBodyRot=yRot-headDiff；headDiff²>2500 → yBodyRot += headDiff*0.2 |
| behind | walkSpeed *= -1 |
| rotO 归一 | yRot-yRotO/yBodyRot-yBodyRotO/xRot-xRotO 各 while 归一 ±180 |
| animStep | += walkSpeed |

### 2.2 rotlerp（源 :890-904）

diff=b-a 归一 ±180；钳 ±max；返回 a+diff。

### 2.3 lookAt（源 :859-878）

xd/zd=目标-自身；yd=(e.bb.y0+e.bb.y1)/2-(y+getHeadHeight())；sd=sqrt(xd²+zd²)；
yRotD=atan2(zd,xd)*180/PI-90；xRotD=atan2(yd,sd)*180/PI；
**xRot = -rotlerp(xRot, xRotD, xMax)**；yRot = rotlerp(yRot, yRotD, yMax)。

### 2.4 updateWalkAnim（源 :628-637）

walkAnimSpeedO=walkAnimSpeed；wst=sqrt((x-xo)²+(z-zo)²)*4 钳 1；walkAnimSpeed += (wst-cur)*0.4；walkAnimPos += walkAnimSpeed。

### 2.5 swing 系（源 :1080-1099, :923-928）

| 项 | 语义 |
|---|---|
| updateAttackAnim | swinging → ++swingTime>=8 → swingTime=0、swinging=false；else swingTime=0；attackAnim=swingTime/8.0 |
| swing() | !swinging 或 swingTime>=3 或 swingTime<0 → swingTime=-1、swinging=true |
| getAttackAnim(a) | diff=attackAnim-oAttackAnim；<0 → +=1；返回 oAttackAnim+diff*a |

### 2.6 getPos/getViewVector（源 :930-966）

getPos(a)：a==1 → 当前；else 插值 xo+(x-xo)*a 等。
getViewVector(a)：插值 rot（a!=1）；yCos=cos(-yRot*DEGRAD-PI)、ySin=sin(同)、xCos=-cos(-xRot*DEGRAD)、xSin=sin(-xRot*DEGRAD)；Vec3(ySin*xCos, xSin, yCos*xCos)。

### 2.7 checkDespawn（源 :1049-1067）

nearestPlayer 存在：removeIfFar（基类 true）且 sd>96² → remove；
noActionTime>600 且 random.nextInt(800)==0 且 removeIfFar 且 sd>32² → remove；else noActionTime=0。

### 2.8 getDamageAfterArmorAbsorb（源 :1116-1123）

absorb=25-getArmorValue()（基类 0 → 25）；v=damage*absorb+dmgSpill；hurtArmor(damage)（空）；
damage=v/25；dmgSpill=v%25。

### 2.9 其他

| 项 | 值 | 源 |
|---|---|---|
| jumpFromGround | yd=0.42 | :844-847 |
| outOfWorld 覆写 | oldHealth=health；hurt(4)；health>=oldHealth → actuallyHurt(4) | :915-921 |
| getMaxHeadXRot | 10 | :854-857 |
| getMaxSpawnClusterSize | 4 | :974-977 |
| isImmobile | health<=0 | :839-842 |
| getPickRadius 覆写 | 无（基类 0.1） | — |
| updateAi 旧 AI | noActionTime++；8 距离注视随机（0.02）；yRotA 随机 ±10；yRot+=yRotA；xRot=defaultLookAngle | :760-802 |

## 3. 源行为笔记

- behind 判定是 `headDiff < -90 || headDiff >= 90`（**>=90 含边界**）。
- lookAt 的 xRot 取负 rotlerp（俯仰角方向反转）。
- getViewVector 的 DEGRAD=PI/180（mc_core 已有）。
- getDamageAfterArmorAbsorb 的 dmgSpill 跨次累积（整数除法余数）。
- getAttackAnim 的 diff<0 → +=1（attackAnim 环绕 0→1）。
- updateAi 的注视逻辑依赖 level->getNearestPlayer/getEntity——经 trait 抽象（035 卡 AI 完整化），
  本卡只移植 yRotA/yRot/xRot 的纯计算部分。

## 4. 映射设计

- anim.rs：`impl Mob { ... }` 扩展（同 crate 跨文件 impl）——动画字段补入 Mob struct
  （walk_anim_speed/walk_anim_pos/anim_step/y_body_rot/y_body_rot_o/o_attack_anim/attack_anim/
  swinging/swing_time/arrow_count/remove_arrow_time/look_time/aim 相关）。
- checkDespawn 的 nearestPlayer 位置经参数（Option<(f32,f32,f32)>）；random 注入。
- unsafe：无。新依赖：无。

## 5. 验收标准（Acceptance）

- [ ] golden rotlerp ≥5 组（±180 归一/max 钳/同角）；lookAt 目标角（xRot 取负）；
- [ ] tick 动画序列（移动→yBodyRot 收敛/behind 翻转 walkSpeed 负/attackAnim 时 yBodyRotT=yRot）；
- [ ] swing 周期（swing()→8 tick 完成/attackAnim 0→1/getAttackAnim 插值环绕）；
- [ ] getViewVector 数值 ≥4 组（f32 位模式：yRot=0/90/180/270 + xRot 俯仰）；
- [ ] getDamageAfterArmorAbsorb dmgSpill 累积（armorValue=0：25 除）；
- [ ] checkDespawn 边界（96² 移除/32²+noActionTime/random 门）；
- [ ] 变异测试 ≥6 个（rotlerp 归一漏、behind >=90 边界反、swing 周期 8→16、getViewVector 符号反、
      dmgSpill 丢失、checkDespawn 96²→32²）；
- [ ] fmt / clippy / test / verify.py 全绿。

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| updateAi 的 getNearestPlayer/getEntity | level 查询 | trait 参数/省略 | AI 完整化属 035 |
| travel 的 move 碰撞 | Entity::move | 035 卡（与 getCubes 集成） | 碰撞需 Level 实体列表 |
| 音效（fallbig/chestopen 等） | level->playSound | trait 钩子 | 客户端表现 |

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | `cargo test -p mc-world --test golden_mob_anim`：18/18 通过（rotlerp 归一/钳 5 组 + lookAt 目标角（yRot=-90/xRot=+3.605 精确 atan2）+ swing 周期 9 次 update（swingTime -1 起）/attackAnim 环绕插值 + getViewVector 俯仰/偏航/插值 + armor absorb dmgSpill 跨次累积 + checkDespawn 96²/近距离清零 + tick 动画 yBodyRot 收敛/behind 翻转 + walkAnim 平滑 + misc） |
| fmt / clippy | --check / -D warnings 全绿（head_diff ±75 保留源双 if，allow manual_clamp 登记） |
| test | mc-core / mc-world / mc-client 全绿 0 失败 |
| verify.py | files=168, generator=golden@PORT-WORLD-025 |
| 变异测试 | 6/6 捕获：rotlerp 归一漏、behind >=90 边界、swing 周期（9 次 update 完成）、getViewVector 俯仰符号、dmgSpill 丢失、checkDespawn 96² |
| 关键发现 | swing 周期：swing() 设 swingTime=-1，**第 9 次** update_attack_anim 才 ++到 8 重置（动画渲染帧为 swingTime 0..7 共 8 帧） |
| 关键发现 | lookAt 的 xRot = **-rotlerp(...)**（俯仰方向反转）；目标 bb 中心低于头部时 xRot 为正（低头角为正） |
| 关键发现 | behind 判定 `headDiff < -90 || headDiff >= 90` 含 >=90 边界 |
| 已知未覆盖 | travel 的 move 碰撞集成与 aiStep 推挤（035 卡）、updateAi 的 getNearestPlayer/getEntity（level 查询）、音效（trait） |
