# 02. 아키텍처와 크레이트 구조 (serge)

> 상태: `apps/`·`crates/` 모노레포·`hyve` 코어 `ref`·웹(DOM)+네이티브(GPU/CPU) 통합 구조는 **확정**, 세부 크레이트 분할은 **제안** · 기준일: 2026-11-25

`serge` 레포는 Cargo 워크스페이스 기반의 모노레포(`apps/`, `crates/`)로 구성합니다(`hyperish/docs`의 `05-development-rules.md` §1). 하나의 공통 UI 코어 위에 **Web(DOM/SSR) 렌더 타깃**과 **Native(GPU/CPU) 렌더 타깃**이 대칭으로 올라갑니다.

## 1. 워크스페이스 디렉터리 구조 (제안)

```
serge/
  apps/
    serge-cli/                 # `hyve-serge` 실행 파일 (`hyve`가 호출하는 번들링·개발 서버·네이티브 실행 단계)
    serge-playground/          # 웹(DOM) 및 네이티브(GPU/CPU) 통합 컴포넌트·120fps 쇼케이스 앱
  crates/
    serge/                     # 사용자 진입 크레이트 (단일 의존성 재수출 + prelude)
    serge-core/                # 뷰 트리, 폼(`hyve-validate`), Suspense/ErrorBoundary/낙관적 UI, 테마·i18n, PaintCtx/ScenePrimitive, 문서 모델과 `Prose` (제안, 2026-12-08)
    serge-macros/              # 공통 UI 문법(QML/Slint + Dioxus rsx! 스타일 `ui!`) proc macro (hyve-parser 참조)
    serge-style/               # 웹·네이티브 공용 스타일·디자인 토큰·레이아웃 IR (웹 타깃에서는 CSS로 직결되어 WASM에 솔버 미포함. 토큰은 웹에서 `var()`·`color-mix()`, 네이티브에서 장면 수집 때 푼 색. 제안, 2026-12-08)
    serge-router/              # 웹(History API) 및 네이티브(네비게이션 스택) 공용 타입 안전 라우터·중첩 레이아웃·가드

    # --- Web (DOM) 타깃 크레이트 ---
    serge-web-dom/             # 모든 DOM/웹 기능 빌더 + Leptos식 템플릿 복제·수술적 패칭 + `persistent_signal`·오프라인 큐·a11y
    serge-web-ssr/             # 스트리밍 HTML SSR·정적 사이트 생성(SSG)·Head 수집(`ui!`의 `Head { .. }`, 제안 2026-12-08) (SSR은 `orbic` `SergeHost` 연동용, SSG 페이지는 번들과 정적 export 양쪽에 실림. export는 제안, 2026-12-08)
    serge-web-ionic/           # Ionic 레퍼런스 기반 적응형 웹 UI 컴포넌트·제스처·트랜지션
    serge-web-dev/             # 최소 CRA 수준의 로컬 개발 서버·HMR (`hyve dev` 연동) + 프로덕션 출력: `orbic`용 번들, 일반 정적 호스트용 정적 export (export는 제안, 2026-12-08)

    # --- 빌드 때만 쓰는 크레이트 (네이티브 전용, 웹 번들·wasm에 들어가지 않음) ---
    serge-asset/               # `web/`의 파일 하나 → 해시 주소와 이미지 크기. `web_asset!`과 `serge-content`가 함께 씀 (제안, 2026-12-25)
    serge-content/             # Markdown + TOML front matter → `serge-core`의 문서 모델(본문·목차·slug·하이라이팅 토큰)로 컴파일, Markdown 이미지 수집 (제안, 2026-12-08)

    # --- Native (GPU + 필수 CPU 폴백) 타깃 크레이트 ---
    serge-native/              # 네이티브 런타임: 유지 트리·시그널 동기화·장면 수집·히트 테스트·입력·UI 작업 실행기·헤드리스 하네스 (제안, 2026-11-25)
    serge-native-layout/       # 네이티브 전용 고속 Flexbox/Grid/절대배치 레이아웃 솔버 (`taffy` 포크 계열, Web WASM 번들과 완전 분리)
    serge-native-gpu/          # GPUI/Rune식 GPU 배칭 렌더 백엔드 (쿼드·경로·그림자·글리프·ExternalTexture 제로카피 합성)
    serge-native-cpu/          # 필수 CPU 소프트웨어 폴백 렌더 백엔드 (동일 ScenePrimitive 소비)
    serge-native-text/         # 네이티브 폰트 탐색, 텍스트 셰이핑, 줄바꿈, 서브픽셀/SDF 글리프 아틀라스
    serge-native-sys/          # 크로스플랫폼 HW(`serge::hw`: 센서·카메라 제로카피·생체인증·펜슬/햅틱·BLE) & SW(`serge::sys`: 네이티브 Alert/ActionSheet·파일·Keychain·알림·딥링크·AccessKit)
    serge-platform-desktop/    # macOS/Windows/Linux 멀티 윈도우·메뉴바/MenuBarExtra·트레이·단축키·로컬 Shm IPC·VSync 어댑터
    serge-platform-ios/        # iOS UIKit/Metal·Safe Area·키보드 회피 어댑터 + Dynamic Island/WidgetKit(`#[ios::live_activity]`) SwiftUI 코드젠 브리지·App Intents
    serge-platform-android/    # Android NativeWindow·Vulkan/GLES·Safe Area·키보드 회피·폴더블 Posture 어댑터 + Ongoing Notification/위젯 Glance 코드젠 브리지

    # --- 공용 통신(3-Tier: In-Process / Shm IPC / Remote Dual-Rail) 및 옵트인 웹뷰 어댑터 ---
    serge-adapter-client/      # 인프로세스(`SharedRingBuf`), 로컬 IPC(OS `shm` + `hyve-serde` RPC), 원격 서버(Dual-Rail) 통합 클라이언트
    serge-adapter-webview/     # [옵트인 전용] 네이티브 창 일부에 `serge-web-dom` 출력물을 웹뷰 서피스로 띄울 때만 사용
```

## 2. 계층 의존 방향과 `hyve` 코어(`ref`) 수직화

```
  [ Web 타깃: serge-web-{dom,ssr,ionic,dev} ]    [ Native 타깃: serge-native-{layout,gpu,cpu,text,sys} + serge-platform-* ]
                       \                                              /
                        ▼                                            ▼
                   [ serge-core / serge-style / serge-router / serge-macros ]
                                             │
                                             ▼ (코어 ref)
                       [ hyve (core / state / parser / serde / api) ]
```

- **단일 반응성 및 UI 문법 (`hyve-state`, `hyve-parser`)**: 웹 타깃과 네이티브 타깃이 모두 `hyve-state`와 `serge-core` 뷰 트리를 공유하므로, 컴포넌트와 비즈니스 상태 로직을 두 번 작성하지 않습니다.
- **네이티브 GPU & CPU 백엔드의 대칭성**: 네이티브 타깃에서는 `serge-core`가 플랫폼 중립 `ScenePrimitive` 리스트를 생성하고, `serge-native-gpu`와 `serge-native-cpu`(필수 폴백)가 동일한 프리미티브를 소비해 렌더링합니다.
- **네이티브 WebView 격리 보장**: `serge-native-*`와 `serge-platform-*` 기본 트리에는 어떠한 WebView 의존성도 링크되지 않습니다. 웹뷰가 꼭 필요한 응용에서만 같은 레포 내의 옵트인 어댑터(`serge-adapter-webview`)를 켜서 `serge-web-dom` 출력물을 웹뷰 서피스로 마운트합니다.
- **웹 프로덕션 출력 두 가지 (제안, 2026-12-08)**: `serge-web-dev`의 프로덕션 빌드는 지금처럼 검증된 번들(`serge-bundle.json`, 해시 에셋, 빌드별 페이지, `03-adapters-and-pipeline.md` §3)을 냅니다. 서버가 있는 앱은 `orbic-adapter-serge`의 `SergeHost`가 이 번들을 그대로 서빙합니다(라우트 가드, CSP, 캐시 헤더, 404, SSR). 여기에 두 번째 출력으로, 검증된 번들을 일반 정적 호스트가 읽는 파일 폴더로 바꿔 쓰는 **정적 export 어댑터**를 더합니다. `serge`는 이때도 파일만 만들고 서빙은 그 호스트가 합니다(`00-overview.md` §3).
  - 내보내는 것: 라우트마다 HTML, 해시 에셋(`assets/`), `404.html`, `public/`의 루트 파일, `sitemap.xml`, `robots.txt`, `_redirects`(301), `_headers`. 파일마다의 규칙은 `03-adapters-and-pipeline.md` §3.6에 있고, 폴더의 자리는 M1에서 정합니다. `_headers`에는 해시 에셋의 immutable 캐시, HTML과 `/pagefind/*`의 재확인 캐시, CSP, `*.pages.dev` 호스트의 `X-Robots-Tag: noindex`를 담습니다. CSP는 `serge-web-ssr`의 상수 하나로 두고 `orbic`과 함께 씁니다.
  - 번들 계약은 바꾸지 않습니다. 외부 호환은 어댑터로 한다는 패밀리 규칙(`hyperish/docs` `00-vision.md`)에 맞고, 보호된 라우트와 SSR 라우트를 SSG로 내지 않는 기존 검사를 그대로 씁니다. 파라미터가 있는 `csr` 라우트는 정적 호스트가 서빙할 수 없으므로 거절합니다. 정적 호스트는 HTML을 내기 전에 권한을 확인하거나 요청 때 렌더할 수 없으므로, 보호된 라우트는 `csr`이어도 거절하고 `ssr` 라우트도 거절합니다. 배포 사이에 이전 배포의 에셋은 남기지 않으므로, 번들 v1의 "현재 및 직전 번들 에셋 제공"은 정적 export에 적용하지 않습니다. `static` 페이지는 배포 사이에 내용이 바뀐 lazy 이미지만 받지 못하고, `hydrate` 페이지는 상호작용도 잃습니다. 어느 쪽이든 새로 고치면 됩니다.
  - 첫 사용처는 hyperish.co이고, 호스팅은 Cloudflare Pages입니다(확정, 2026-12-08). `_headers`·`_redirects`는 Cloudflare Pages가 읽는 형식입니다.
  - **지금 코드 (41dea66)**: 정적 export 어댑터는 없습니다. 프로덕션 빌드는 SSG 페이지를 `pages/<buildId>/<n>.html`로만 쓰고(`crates/serge-web-dev/src/production.rs:306`), URL과 파일의 대응은 `serge-bundle.json`에만 있으며(같은 파일 453, 481), `/`만 `index.html`로 복사합니다(같은 파일 471-480). 그래서 여러 페이지 사이트는 지금 `SergeHost` 없이 서빙할 수 없습니다. 보호된 라우트나 SSR 라우트를 SSG로 지정하면 빌드가 실패하는 검사는 있습니다(같은 파일 300-304).
- **스타일 출력의 자리 (제안, 2026-12-08)**: 테마 변수 블록과 위젯 기본 CSS(kind 클래스)는 SSR과 DOM이 함께 읽는 한 곳에서 만들고, `serge-web-dev`가 빌드 때 해시된 `serge.css`로 써서 모든 페이지의 `<head>`에 링크합니다. `serge-web-dom`의 런타임 주입은 대비책으로만 남습니다. 위젯의 HTML 모양(태그·클래스·구조)도 `serge-web-dom`과 `serge-web-ssr`이 따로 쓰지 않고 `serge-core`의 표 하나(`Kind::shape()`)를 읽습니다. 토큰이 타깃별로 어떻게 나가는지는 `00-overview.md` §1에 있습니다.
  - **지금 코드 (M2, 2026-12-14)**: 변수 블록·기본 CSS·kind 규칙은 `serge_core::css::stylesheet`(`crates/serge-core/src/css.rs`)가 앱 팔레트로 만듭니다. 프로덕션 빌드는 앱의 export v2 결과에서 그 글을 받아(`stylesheet`, `03-adapters-and-pipeline.md` §3.3) 해시 에셋으로 쓰고 셸의 head에 링크하므로, `static`·`hydrate` 페이지와 CSR 셸이 모두 같은 링크를 가집니다(`crates/serge-web-dev/src/production.rs`의 `stylesheet_asset`). `serge-web-dom`은 링크가 없을 때만 같은 글을 주입합니다.
  - **위젯 모양 (M2, 2026-12-14)**: `Kind::shape()`(`crates/serge-core/src/shape.rs`)가 태그·클래스·고정 속성(`type`, 슬라이더의 `step="any"`)·안쪽 요소(체크박스의 입력·라벨, 진행 막대의 채움)와, 글자·입력 상태·채움이 들어가는 자리를 한 표로 둡니다. SSR(`render_widget`)과 DOM(`create`, `parts`, 하이드레이션 때의 구조 확인)이 이 표를 읽고, 진행 막대 채움의 `style`(`progress_fill_style`)과 숫자 속성의 글자(`number_attribute`)도 같은 함수를 씁니다. SSR은 속성을 이름순(`BTreeMap`)이 아니라 DOM이 받는 순서(`class`, 고정 속성, `style`, 위젯 속성, `web::` 속성)로 씁니다.
- **빌드 때만 쓰는 `serge-content` (제안, 2026-12-08)**: Markdown과 TOML front matter를 타입 있는 문서 모델(본문, 목차와 slug, 하이라이팅 토큰)로 바꿉니다.
  - 문서 모델 타입(본문·목차·하이라이팅 토큰)은 `serge-core`에 두어 모든 타깃에서 컴파일되고, `serge-content`는 그 모델을 만드는 컴파일러(`pulldown-cmark`·`syntect`·`imagesize`)만 담습니다.
  - front matter는 `hyve-parser`의 TOML 파서로 읽어, 오류가 `.md` 파일의 줄을 가리키게 합니다. 하이라이팅은 테마 토큰 클래스로 내므로 라이트·다크는 CSS가 맡습니다. Markdown 안의 이미지는 웹 빌드 전에 앱의 `web/`으로 옮겨, 다른 에셋처럼 해시와 크기를 받게 합니다.
  - 네이티브에서 도는 빌드 경로(내보내기 바이너리, 빌드 단계)에서만 링크하고, 웹 번들(wasm)에는 들어가지 않습니다. `crates/serge/tests/deps.rs`의 의존성 경계 검사에 이것을 더해, wasm 트리에 `serge-content`·`pulldown-cmark`·`syntect`가 없음을 확인합니다.
  - **부르는 자리 (제안, 2026-12-25)**: 앱의 `build.rs`가 부릅니다(`[build-dependencies]`). 결과는 `OUT_DIR`의 Rust 식이고 앱은 `serge::content!()`로 넣습니다(`01-dx-and-dsl.md` §1 "Markdown 문서").
    - 이유: 빌드 의존성은 어느 타깃의 프로그램에도 링크되지 않아, 앱 코드에 `cfg`가 필요 없습니다. `build.rs`는 wasm 컴파일보다 먼저, 따라서 `web/`을 복사하기 전에 돌므로 Markdown 이미지가 `web/content/`에 제때 있습니다. 문서의 오류는 무엇을 컴파일하기 전에 나옵니다.
    - 고르지 않은 방식: export 때 실행하기. 웹 빌드가 이미 `web/`을 복사한 뒤이고, `static` 컴포넌트는 wasm으로도 컴파일되므로 앱이 문서를 읽는 코드마다 `cfg`를 달아야 합니다. `serge-macros`의 매크로로 하기는 모든 serge 앱이 syntect를 컴파일하게 만듭니다.
    - `serge-content`는 `serge-core`에 의존하지 않습니다. 모델의 Rust 식을 글로 쓰고, 맞는지는 앱의 컴파일러가 확인합니다. 의존하면 빌드 스크립트용으로 `hyve`와 `tokio`를 한 번 더 컴파일합니다.
    - `serge-asset` (제안, 2026-12-25): `web_asset!`이 파일의 해시 주소와 이미지 크기를 읽던 코드를 작은 크레이트로 옮겼습니다. proc macro 크레이트는 일반 함수를 내보낼 수 없어, 그대로 두면 `serge-content`가 같은 규칙(해시, EXIF 회전, SVG 크기)을 한 번 더 써야 합니다. 둘이 어긋나면 Markdown 이미지만 번들에 없는 주소를 가집니다.
    - 비용 (2026-12-25, Apple Silicon, rustc 1.100): 문서 100쪽을 흉내 낸 3.9MB의 식을 컴파일하는 데 1.6초입니다.
  - 앱의 정적 라우트가 그 모델을 `Prose` 노드로 그립니다. `Prose`는 이번 단계에서 웹·SSR 전용이며, 단일 UI 문법 원칙(`00-overview.md` §1, 이 문서 §2 "단일 반응성 및 UI 문법": 같은 `ui!` 트리가 모든 타깃에서 돎)의 예외입니다. 결정 기록은 `04-open-questions.md`의 "`Prose`"에 있습니다.
  - 쓰는 라이브러리는 §3 끝의 "사이트와 문서 파이프라인의 포크·의존성"에 있습니다. 구현했습니다(2026-12-25, 공개 전). crates.io에는 `serge-asset`이 `serge-macros`와 `serge-content`보다 먼저 올라가야 합니다.

## 3. 확정 MIT 포크 스택 및 내부 코어 `unit optimization` 타깃 (2026-11-19 확정)

표의 버전·라이선스는 crates.io 레지스트리(`cargo info <크레이트>@<버전>`)에서 2026-11-24에 확인한 스냅샷입니다. 확정된 것은 베이스 크레이트의 선택이며, 포크 기준 리비전은 착수 시점에 다시 확인해 고정합니다(`hyperish/docs` `05-development-rules.md` §7).

| 모듈 | 베이스 크레이트 (확인 버전 · 라이선스) | 포크 후 내부 코어 개조(1·2단계 `unit optimization`) 방향 |
|---|---|---|
| `serge-web-dom` | `tachys` (`0.3.0-rc1`, `MIT`) | 극단적 제네릭 튜플 중첩(컴파일 시간·WASM 팽창)을 걷어내고 `serge-macros`(`ui!`)가 정적 `<template>` + 고정 슬롯 오프셋 패칭 코드만 직접 방출하도록 경량화 |
| `serge-native-layout` | `taffy` (`0.15.1`, `MIT`) | Web WASM 번들과 완전 분리; `serge-style`의 **컴팩트 SoA 스타일 테이블 + 더티 서브트리 증분 계산**으로 내부 메모리 레이아웃 개조 |
| `serge-native-gpu` | `wgpu` (`30.0.2`, `MIT OR Apache-2.0`) + `vello` (`0.12.0`, `Apache-2.0 OR MIT`) *(GPUI는 아키텍처 레퍼런스 전용, 포크 금지)* | Phase 1은 단일 거대 인스턴스 버퍼 배칭(프레임당 1~3 드로우콜)으로 `wgpu` 제출 오버헤드 극소화 → Phase 2~3은 `ScenePrimitive` 아래를 **`wgpu-hal` 직결 또는 네이티브 Metal/Vulkan 직접 백엔드**로 교체 |
| `serge-native-cpu` | `vello_cpu` (`0.4.0`, `Apache-2.0 OR MIT`) | `vello`와 동일 씬 모델을 공유하는 SIMD 소프트웨어 래스터라이저로 필수 CPU 폴백 대칭 구현 |
| `serge-native-text` | `parley` (`0.13.0`, `Apache-2.0 OR MIT`) + `swash` (`0.2.10`, `Apache-2.0 OR MIT`) | Linebender 텍스트 셰이핑·글리프 래스터라이저를 `serge-native-gpu`/`cpu` 아틀라스에 직결 |
| `serge-platform-*` · `serge-native-sys` | `winit` (`0.31.0-beta.4`, `Apache-2.0` — **포크 없는 외부 의존성 전용**), `accesskit` (`0.25.2`, `MIT OR Apache-2.0`) | `winit`은 외부 의존성으로만 사용해 순수 MIT 유지; 추후 OS 창 제어 최적화 필요 시 `raw-window-handle`(`0.6.2`, `MIT OR Apache-2.0 OR Zlib`) 기반 자체 MIT OS 어댑터로 대체 |

### 3.1 Phase 1 착수 방식 (2026-11-25)

포크 표의 베이스 크레이트 선택은 그대로이고, Phase 1 프로토타입은 포크를 만들지 않고 베이스 크레이트를 정확한 버전(`=`)으로 고정해 의존합니다. 달라진 점은 `05-implementation-plan.md`의 포크 기록에 있고, 소스 편입과 원본 대비 측정(§3 포크 검증)은 **미완**입니다.

- `serge-native-layout`: `taffy` `=0.15.1` (확인 시점의 최신 `0.16.0`은 공개 하루째라 보류).
- `serge-native-cpu`: `vello_cpu` `=0.4.0`. 글리프도 `vello_cpu`가 `parley`의 폰트 데이터로 그리므로 `swash`는 쓰지 않습니다(확정의 실행 방식을 바꿈).
- `serge-native-text`: `parley` `=0.13.0`. Linux에서는 `fontique` `=0.13.0`의 `fontconfig-dlopen`을 켜 fontconfig를 실행 시점에 불러오므로 빌드에 개발 패키지·`pkg-config`가 필요 없습니다.
- `serge-web-dom`: `tachys`는 레퍼런스로만 보고 직접 구현합니다. 포크 방향이 내부를 다시 쓰는 것이고 `tachys`는 `reactive_graph`에 묶여 있어 `hyve-state`와 맞지 않습니다(확정의 실행 방식을 바꿈).
- `serge-platform-desktop`: `winit` `=0.30.13`(표의 `0.31.0-beta.4` 대신 안정판), CPU 프레임 표시에 `softbuffer` `=0.4.8`(새 외부 의존성, `MIT OR Apache-2.0`). 창을 만든 뒤 폴백 정책대로 GPU 표면·디바이스를 만들어 보고, 실패하면 CPU로 그립니다. 링크가 여는 `http`·`https` 주소는 `webbrowser` `=1.2.8`(새 외부 의존성, `MIT OR Apache-2.0`, 2026-12-14 `cargo info`로 확인)로 OS의 기본 브라우저에 넘깁니다(`03-adapters-and-pipeline.md` §1.1 링크 활성화). 같은 일을 하는 `open` `5.4.5`(`MIT`)는 iOS에서 탈옥 기기의 `uiopen` 명령을 부르고 Android에서는 Intent를 쓰지 않아 고르지 않았습니다. `webbrowser`가 끌어오는 `jni` `0.22.4`·`ndk-context`·`objc2` `0.6.5`·`objc2-foundation`·`objc2-app-kit` `0.3.2`·`url`·`log`는 이미 `Cargo.lock`에 있던 것이라 새로 들어오는 크레이트는 그것 하나입니다.
- `serge-native-gpu`: `wgpu` `=30.0.2`(`metal`·`vulkan`·`dx12`·`wgsl`만, 기본 기능 끔). 표의 `vello` `0.12.0`은 Phase 2 이후라 아직 쓰지 않습니다. 글리프와 경로의 커버리지 마스크는 `swash`가 아니라 CPU 경로와 같은 `vello_cpu`가 만듭니다(`serge-native-cpu`의 `MaskRasterizer`). 같은 래스터라이저라 두 경로의 글자가 같게 나오고 새 의존성이 없습니다. 구조와 허용 오차는 `03-adapters-and-pipeline.md` §1.2에 있습니다.
- `serge-web-dev`: 웹 전용 앱의 라이브러리 exporter(`03-adapters-and-pipeline.md` §3.3)를 불러오는 데 `libloading` `=0.8.9`(`ISC`, 2026-12-14 `cargo metadata`로 확인)를 씁니다. iOS 셸과 핫패치가 이미 같은 버전을 써서 `Cargo.lock`에 새 크레이트는 없습니다.
- 매크로: `syn` `2.0.119`(표의 `3.0.10` 대신. 생태계의 `quote`·`proc-macro2`와 맞춤).
- 원격 전송(네이티브): `hyper` `=1.12.0`, `hyper-util` `=0.1.21`, `http-body-util` `=0.1.5`, `http` `=1.5.0`, `bytes` `=1.12.2`. 개발 도구: `serde_json` `=1.0.154`. 모두 `MIT` 또는 `MIT OR Apache-2.0`.
- 원격 전송의 TLS(네이티브, 2026-11-25, 라이선스는 `cargo metadata`로 확인): `hyper-rustls` `=0.27.10`, `rustls` `=0.23.46`, `tokio-rustls` `0.26.6`(이상 `Apache-2.0 OR ISC OR MIT` 또는 `MIT OR Apache-2.0`), `rustls-platform-verifier` `=0.7.1`(`MIT OR Apache-2.0`). 이들이 끌어오는 것: `ring` `0.17.14`(`Apache-2.0 AND ISC`), `rustls-webpki` `0.103.17`·`untrusted` `0.9.0`(`ISC`), `rustls-pki-types` `1.16.0`·`zeroize` `1.9.2`·`getrandom` `0.2.17`(`MIT OR Apache-2.0`), `subtle` `2.6.1`(`BSD-3-Clause`), macOS·iOS의 `security-framework` `3.7.0`·`security-framework-sys` `2.17.0`·`core-foundation` `0.10.1`(`MIT OR Apache-2.0`), Linux의 `rustls-native-certs` `0.8.5`(`Apache-2.0 OR ISC OR MIT`)·`openssl-probe` `0.2.2`(`MIT OR Apache-2.0`), Windows의 `schannel` `0.1.30`(`MIT`), Android의 `rustls-platform-verifier-android` `0.2.0`(`MIT OR Apache-2.0`), `webpki-root-certs` `1.0.12`(`CDLA-Permissive-2.0`, 인증서 데이터). 모두 포크하지 않는 외부 의존성이고 `MIT` 코드와 함께 배포할 수 있는 허용 라이선스입니다. 암호 구현은 `aws-lc-rs` 대신 `ring`입니다(빌드에 CMake가 필요 없고 교차 컴파일이 쉬움). 웹 빌드에는 들어가지 않습니다(`crates/serge/tests/deps.rs`). 테스트 전용: `rcgen` `=0.14.10`(`MIT OR Apache-2.0`)과 그 의존성.
- 최소 Rust 버전은 워크스페이스 전체 `1.94`입니다(쇼케이스가 링크하는 `orbic`의 요구).

외부 의존성(포크하지 않음, 2026-11-24 `cargo info` 확인): 웹 바인딩 `wasm-bindgen` (`0.2.130`), `wasm-bindgen-futures` (`0.4.80`), `web-sys` (`0.3.107`), `js-sys` (`0.3.107`), 매크로용 `syn` (`3.0.10`), `quote` (`1.0.47`), `proc-macro2` (`1.0.107`) — 모두 `MIT OR Apache-2.0`. 네이티브의 비동기 I/O는 패밀리 공통 런타임 `tokio` (`1.54.1`, `MIT`)를 쓰고, 웹은 브라우저 이벤트 루프를 씁니다(`hyve/docs/02-architecture.md` §2.5). 이 목록에 없는 의존성은 `hyperish/docs` `05-development-rules.md` §7의 외부 의존성 규칙에 따라 추가 기록합니다.

### 선택형 네이티브 어댑터 (2026-11-26)

`serge/native-system`은 데스크톱 클립보드에 arboard 3.7.0, 파일·메시지 패널에 rfd 0.18.0, 사용자별 앱 데이터 경로에 directories 6.0.0을 사용합니다. `desktop-system`은 global-hotkey 0.10.0으로 OS 전역 단축키를 등록하며 창의 이벤트 루프에서 명령을 받습니다. rfd는 MIT, 나머지는 MIT 또는 Apache-2.0입니다. Linux X11 인수에서 실제 GTK 패널, xclip, OS 키 이벤트를 사용합니다. [시스템 어댑터](../crates/serge-native-sys/src/lib.rs) · [X11 인수](../apps/serge-playground/tests/system_x11.rs)

directories 6.0.0이 의존하는 `dirs-sys` 0.5.0(MIT 또는 Apache-2.0)은 `option-ext` 0.2.0을 플랫폼 조건 없이 끌어오며, 그 라이선스는 `MPL-2.0`입니다(2026-12-08 기록, 레지스트리 소스의 `Cargo.toml`과 `Cargo.lock`으로 확인). 아래 Wry 쪽 크레이트와 달리 이 크레이트는 `serge/native-system`을 켠 macOS·Windows·Linux 빌드에 컴파일됩니다([`Cargo.toml`](../crates/serge-native-sys/Cargo.toml)의 데스크톱 의존성). `dirs-sys`가 플랫폼 조건 없이 `extern crate option_ext`를 두기 때문이고, 그 코드를 실제로 부르는 것은 macOS가 아닌 Unix(Linux)의 `xdg_user_dirs` 모듈뿐입니다(`dirs-sys` 0.5.0 `src/lib.rs`). `MPL-2.0`은 파일 단위 카피레프트라 `hyperish/docs` `05-development-rules.md` §7의 6번이 외부 의존성에 요구하는 허용 라이선스가 아니므로, 이 크레이트는 그 규칙을 채우지 못합니다. `MIT`를 고를 수 없으므로 포크하거나 개조하지도 않습니다(같은 절 1번). 규칙의 예외로 두고 이대로 쓸지, `directories`를 바꿀지는 사용자가 정합니다(`04-open-questions.md` #8).

`serge/webview`는 Wry 0.58.0(MIT 또는 Apache-2.0)을 선택적으로 연결합니다. macOS WKWebView와 Linux X11 WebKitGTK의 로컬 자식 문서에서 양방향 레일과 문서 재로딩을 검증했습니다. [웹뷰 동기화 계약](03-adapters-and-pipeline.md#webview-v1) · [인수 테스트](../apps/serge-playground/tests/webview.rs)

Wry 0.58.0의 의존성 가운데 `MPL-2.0` 크레이트가 `Cargo.lock`에 있습니다(2026-12-08 기록). Wry가 Android에서만 쓰는 `dom_query` 0.30.0(`MIT`)이 `cssparser` 0.38.0과 `selectors` 0.41.0을 끌어오고, `cssparser`가 `cssparser-macros` 0.7.1과 `dtoa-short` 0.3.5를 끌어옵니다. 이 넷의 라이선스는 모두 `MPL-2.0`입니다(2026-12-08, 레지스트리 소스의 각 `Cargo.toml`로 확인). 지금은 serge의 어느 빌드에도 컴파일되지 않습니다. Wry는 `dom_query`를 Android 타깃에서만 의존하고(Wry 0.58.0 `Cargo.toml`의 `target_os = "android"` 의존성), `serge-adapter-webview`는 Wry를 macOS·iOS·Windows·Linux에서만 의존하며 Android에서는 JNI로 시스템 WebView를 붙입니다([`Cargo.toml`](../crates/serge-adapter-webview/Cargo.toml)). `Cargo.lock`은 모든 타깃의 의존성을 함께 풀어 적으므로 목록에만 남습니다. `MIT`를 고를 수 없으므로 포크하거나 개조하지 않습니다(`hyperish/docs` `05-development-rules.md` §7의 1번). `MPL-2.0`은 수정하지 않은 파일을 `MIT` 코드와 함께 배포할 수 있지만, 배포할 때 그 파일의 소스를 받을 수 있게 해야 하는 파일 단위 카피레프트라 같은 절 6번이 외부 의존성에 요구하는 허용 라이선스가 아닙니다. 이 넷은 지금 컴파일되지 않아 배포물에 들어가지 않습니다. Wry를 올리거나 Android에서도 Wry를 쓰게 되어 실제로 링크되면 다시 정합니다. 이미 빌드에 들어가는 `MPL-2.0` 크레이트는 위 `option-ext`입니다.


기기의 보안 저장소는 keyring 3.6.3(MIT 또는 Apache-2.0)으로 Apple Keychain·Windows Credential Manager·Linux Secret Service를 사용합니다. Android는 앱 전용 Keystore의 AES-GCM 키와 원자적 파일 교체를 사용합니다. Android NDK 0.9.0과 JNI 0.22.4로 센서 큐·AAudio·사용자 대화상자에 접근합니다. Apple에서는 objc2 0.6.5, objc2-core-motion 및 objc2-local-authentication 0.3.2로 Core Motion과 LAContext를 호출합니다. [기기 SDK 소스](../crates/serge-native-sys/src/) · [의존성](../crates/serge-native-sys/Cargo.toml)

기기 어댑터의 선택 기능은 `serge/bluetooth`의 btleplug 0.13.5(BSD-3-Clause), `serge/midi`의 midir 0.11.2(MIT), Apple Metal과 Android Vulkan용 `serge/native-camera`입니다. Android는 ash 0.38(MIT 또는 Apache-2.0)과 NDK 미디어 API로 가져온 카메라 버퍼를 샘플링합니다. Android BLE DEX를 만드는 스크립트가 원본 리비전과 체크섬을 확인합니다. Android MIDI는 API 29 이상을 사용합니다. Apple 마이크는 objc2-av-foundation 및 objc2-avf-audio 0.3.2(MIT 선택 가능)로 권한, AVAudioEngine, 샘플 링을 연결합니다. 폴더블 기능을 선택한 Android 앱은 AndroidX WindowManager 1.3.0과 Core 1.8.0(Apache-2.0)을 사용합니다. [BLE 소스와 고지](../crates/serge-native-sys/android/ble/) · [기기 SDK](../crates/serge-native-sys/src/) · [카메라 텍스처](../crates/serge-native-gpu/src/camera.rs)

2026-11-26에 Taffy 0.15.1의 트리 뷰를 Serge의 배열 인덱스에 맞춰 편입했습니다. Flexbox 계산은 원본을 쓰며 페인트와 히트 테스트가 반올림 결과 배열을 공유합니다. Parley 0.13.0의 글리프 위치 계산은 씬 글리프를 직접 생성하고, 측정·페인트가 캐시된 문단을 빌립니다. CPU 프레임과 마스크는 Vello의 `PixmapMut`에 RGBA 버퍼를 바로 전달합니다. [Taffy 소스와 MIT 고지](../crates/serge-native-layout/src/compact/) · [Parley 소스와 MIT 고지](../crates/serge-native-text/src/glyph_run/) · [CPU 출력](../crates/serge-native-cpu/src/lib.rs)

모바일 서명에는 P-256과 SHA-256을 씁니다. AndroidKeyStore의 명명된 개인 키는 내보낼 수 없고 장치별 하드웨어 보호 여부를 확인할 수 있습니다. Apple은 Security framework 3.7.0의 SecKey와 Secure Enclave로 일시 키를 생성합니다. 기본 보호는 장치가 잠금 해제된 동안이며 백그라운드에서 서명할 앱은 최초 잠금 해제 이후 접근을 명시할 수 있습니다. [Android 키](../crates/serge-native-sys/src/android/signing.rs) · [Apple 키](../crates/serge-native-sys/src/apple.rs) · [Apple 접근 정책](https://developer.apple.com/documentation/security/protecting-keys-with-the-secure-enclave)

### 사이트와 문서 파이프라인의 포크·의존성 (제안, 2026-12-08)

"상용 수준 폴리싱"의 첫 합격 기준은 hyperish.co를 serge로 만드는 것입니다(확정, 2026-12-08). 아래는 그 사이트의 문서·하이라이팅·이미지·검색·head에 쓸 계획입니다. `pulldown-cmark`, `syntect`, `imagesize`와 Pagefind는 들어왔고(2026-12-25), 나머지는 **계획**이며 아직 어느 `Cargo.toml`에도 없습니다. 버전·라이선스는 2026-12-08에 crates.io(`cargo info`)와 GitHub에서 확인한 스냅샷이고, 포크 기준 리비전은 착수 때 다시 확인해 고정합니다(`hyperish/docs` `05-development-rules.md` §7의 1번). 포크 후보는 정확한 버전(`=x.y.z`)으로 고정한 의존으로 시작하고, 첫 패치가 필요할 때 소스를 편입합니다(같은 절 8번).

| 모듈 | 베이스 크레이트 (확인 버전 · 라이선스) | 쓰는 방식과 포크 방향 |
|---|---|---|
| `serge-content` (Markdown) | `pulldown-cmark` (`0.13.6`, `MIT`) | 포크 후보. `=0.13.6`으로 고정해 의존하고 첫 패치 때 소스를 편입합니다. 이벤트 스트림을 중간 HTML 없이 타입 있는 문서 모델로 바꿉니다. |
| `serge-content` (코드 하이라이팅) | `syntect` (`5.3.0`, `MIT`) | 외부 의존성. `default-features = false, features = ["parsing", "default-syntaxes", "yaml-load", "regex-fancy"]`로 순수 Rust 정규식(`fancy-regex`)을 써서 C 라이브러리(Oniguruma) 없이 빌드합니다. 쓰지 않는 테마와 HTML 출력은 뺐습니다(제안, 2026-12-25. 전에는 `default-fancy`). 문법의 출처와 라이선스는 아래 "하이라이팅 문법"에 있습니다. |
| `serge-asset`: `web_asset!`과 `serge-content`의 이미지 크기 | `imagesize` (`0.15.0`, `MIT`) | 외부 의존성. 파일 헤더만 읽어 너비·높이를 얻습니다. SVG는 `viewBox`를 직접 읽습니다. |
| 이미지 리사이즈·네이티브 디코딩 (나중) | `image` (`0.25`, `MIT OR Apache-2.0`. 확인 시 최신 `0.25.10`) | 외부 의존성. 이번 단계에서는 들이지 않고, srcset 반응형 이미지와 네이티브 이미지 프리미티브를 만들 때 씁니다. |
| 사이트 검색 (정적 export 뒤의 빌드 도구) | Pagefind (`1.6.0`, `MIT`. crates.io `pagefind`) | 링크하지 않는 외부 빌드 도구. export한 폴더에 실행해 색인을 만들며, serge의 바이너리와 wasm에는 들어가지 않습니다. `serge-web-dev`가 정확히 이 버전을 찾습니다(제안, 2026-12-25, `03-adapters-and-pipeline.md` §3.6 "검색"). 색인할 영역은 `web::data_pagefind_body`로 표시하고, `/pagefind/pagefind.js`는 `inline_js`의 `import()`로 불러옵니다. |
| head 수집기 (`serge-web-ssr`, hydrate 라우트의 클라이언트 제목은 `serge-web-dom`) | `leptos_meta` (`0.8`, `MIT`. 확인 시 `0.8.7`) | 레퍼런스. 같은 항목이 여럿이면 마지막 값을 씁니다. 원본은 `leptos`(`0.8`)에 의존하고, 그 부분을 `serge`의 뷰 스코프로 바꾸는 것은 원본의 내부를 바꾸는 개조입니다. 그래서 의존으로 들이지 않고 레퍼런스로 삼아 자체 구현하며, 가져온 코드에는 고지를 남깁니다(`hyperish/docs` `05-development-rules.md` §7의 8번, 위 §3.1의 `tachys`와 같음). |

**하이라이팅 문법 (제안, 2026-12-25).** `serge-content`가 이름을 받는 언어마다 문법의 출처와 라이선스입니다.

| 언어 | 문법 | 라이선스 |
|---|---|---|
| Rust, shell, JavaScript, JSON, SQL | syntect 5.3.0에 든 기본 묶음. 원본은 `sublimehq/Packages`의 리비전 `fa6b8629c95041bf262d4c1dab95c456a0530122`입니다(syntect `v5.3.0`의 서브모듈). | 저장소 `LICENSE`: 복사·사용·수정·판매·배포를 허락하고 보증하지 않음. `Rust/`는 따로 MIT(`Rust/LICENSE.txt`) |
| TOML, TypeScript | `crates/serge-content/syntaxes/`의 두 파일. serge가 직접 썼고 다른 문법에서 옮기지 않았습니다. | MIT (serge) |

- 기본 묶음에는 다른 언어도 있지만, 여기에 라이선스를 적은 언어만 이름을 받습니다. 언어를 더할 때 이 표에 먼저 적습니다. 묶음은 syntect 크레이트에 든 채로 빌드 때만 쓰이고, serge의 크레이트나 앱에 다시 실리지 않습니다.
- TOML과 TypeScript를 직접 쓴 이유: 흔히 쓰는 TypeScript 문법(`microsoft/TypeScript-Sublime-Plugin`)은 Apache-2.0 단독이라 이 저장소에 편입할 수 없습니다(`hyperish/docs` `05-development-rules.md` §7의 1번). 우리가 내는 토큰은 여섯 종류뿐이라 작은 문법으로 충분하고, 계획에 있던 `tree-sitter-highlight`와 C 컴파일러가 필요 없습니다.
- syntect가 끌어오는 크레이트(`fancy-regex` 0.16.2, `regex-automata`, `regex-syntax`, `bincode` 1.3.3, `flate2`, `yaml-rust` 0.4.5 등)는 모두 MIT를 고를 수 있습니다(2026-12-25, `cargo metadata`의 `license`로 확인). `bincode` 1.x와 `yaml-rust`는 더 관리되지 않는 크레이트입니다. 빌드 때 우리와 syntect가 넣은 문법만 읽으므로 받아들입니다.

레이아웃·텍스트·접근성은 위 확정 표의 `taffy`(`MIT`), `parley`(`Apache-2.0 OR MIT`), `accesskit`(`MIT OR Apache-2.0`)을 그대로 쓰고 새로 들이지 않습니다.

쓰지 않기로 한 것:
- `palette` (`0.7.7`, `MIT OR Apache-2.0`)의 `Wcag21RelativeContrast`: 앱 팔레트의 대비 검사(M2, 2026-12-14)에 쓸 수 있지만 색 공간 크레이트 전체를 들이게 됩니다. 그래서 WCAG 2.1의 상대 휘도와 대비비 정의(약 20줄)를 `serge-style`에 직접 씁니다(`contrast_ratio`). 2026-12-14에 로컬 레지스트리의 소스로 버전·라이선스·트레이트를 확인했습니다.
- `comrak` (`BSD-2-Clause`, 확인 시 `1.3.0`): `MIT`를 고를 수 없어 포크할 수 없습니다. Markdown은 `pulldown-cmark`로 합니다.
- `lightningcss` (`MPL-2.0`, 확인 시 `1.0.0-alpha.72`): 포크할 수 없고, serge가 CSS를 직접 만들므로 의존성으로도 쓰지 않습니다. `Cargo.lock`에 이미 있는 MPL-2.0 크레이트는 위 "선택형 네이티브 어댑터"에 기록했습니다. 웹뷰 어댑터 쪽(`cssparser`·`selectors` 등)은 지금 어느 빌드에도 컴파일되지 않고, `option-ext`는 데스크톱 시스템 어댑터의 빌드에 컴파일됩니다.
- Zola: GitHub 기본 브랜치의 `LICENSE`가 `EUPL-1.2`입니다(2026-12-08 확인, 바뀐 버전은 확인하지 않음). 정적 사이트 생성기의 레퍼런스로만 보고 코드를 가져오지 않습니다.
