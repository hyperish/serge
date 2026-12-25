# hyperish/serge

하이퍼리쉬(Hyperish) 프레임워크 패밀리의 **웹(DOM) · 네이티브(GPU/CPU) 통합 크로스플랫폼 UI 프레임워크** 레포입니다.

> **상태: 0.x 프리뷰입니다.** API와 CLI는 릴리스마다 바뀔 수 있고, 지금까지는 패치 버전(0.1.x)에서도 호환을 깨는 변경이 있었습니다. `hyve`·`orbic`·`serge`는 한 버전으로 함께 릴리스하고 서로를 정확한 버전(예: `=0.1.4`)으로 고정하므로, 셋을 함께 올립니다. 바뀐 점은 [CHANGELOG.md](CHANGELOG.md)에, 보안 문제를 비공개로 알리는 방법과 지원 버전은 [SECURITY.md](SECURITY.md)에 있습니다.

```rust
use hyve::prelude::*;
use serge::prelude::*;

#[component]
pub fn CounterCard() -> Element {
    let mut count = signal(0);

    // 이 컴포넌트 한 벌이:
    // • Web 타깃에서는 실제 DOM (Leptos식 세밀한 시그널 패칭)으로,
    // • Desktop / iOS / Android에서는 WebView 없이 GPU (+ 필수 CPU 폴백)로 렌더링됩니다.
    ui! {
        Card { padding: 16px, gap: 12px,
            Text { "Count: {count()}" }
            Button {
                text: "Increment",
                clicked => { count += 1; }
            }
        }
    }
}
```

## 왜 `serge`인가?

| 기존 UI 스택의 한계 | `serge`의 해답 |
|---|---|
| **Electron / Tauri**: 데스크톱·모바일 앱인데 결국 무거운 OS WebView에 갇혀 메모리와 렌더링 한계가 명확함 | **WebView 없는 순수 GPU 네이티브 + 필수 CPU 폴백**: 네이티브(Desktop·iOS·Android)는 GPUI/Rune식 GPU 배칭(+CPU 폴백)으로 직접 그리고, 웹뷰가 꼭 필요한 경우에만 옵트인 어댑터로 격리 |
| **Flutter**: 웹에서도 DOM 대신 캔버스 통째로 그려 웹 표준·SEO·번들 크기에서 불리함 | **웹에서는 진짜 DOM, 네이티브에서는 진짜 GPU**: 하나의 UI 문법을 쓰되 웹 타깃은 Leptos식 세밀한 실제 DOM으로(`ssg`로 지정한 공개 라우트는 빌드할 때 HTML로 미리 렌더링하고, `ssr`로 지정한 라우트는 앱이 구현한 `SergeSsrHandler`로 orbic이 요청마다 렌더링), 네이티브 타깃은 GPU/CPU 프리미티브로 출력 |
| **구조를 강제하는 프레임워크**: UI 조각 외에 상태·라우팅·권한 가드가 흩어지거나 아키텍처 확장이 막힘 | **조립은 체이닝(`feature()`), 뷰는 proc macro DSL(`ui!`)**: 기능·라우트·가드 조립은 `orbic::component()`와 대칭되는 Rust 체이닝(`serge::feature().provide().wrap().route()`)으로, 화면 마크업은 proc macro DSL(`ui!`)로 역할을 명확히 분리하고 저수준 `PaintCtx` 탈출구를 개방 |

## 써 보기 (1차 프로토타입, 2026-11-25)

`apps/serge-playground`는 위 `CounterCard`와 [`01-dx-and-dsl.md`](docs/01-dx-and-dsl.md)의 예시(`project_feature`·`ProjectEditorCard`·`RealtimeTelemetry`)를 한 앱으로 묶은 쇼케이스입니다. 워크스페이스가 `hyve`·`orbic`을 형제 경로(`../hyve`, `../orbic`)로 의존하므로 이 레포 옆에 두 레포가 있어야 합니다. Rust `1.94` 이상이 필요합니다.

**데스크톱 창** (백엔드를 같은 프로세스에서 실행, 포트 없음):

```sh
cargo run -p serge-playground --features server
```

**웹 브라우저** (`hyve dev`, 명령 하나):

```sh
# 처음 한 번: hyve와 두 프레임워크의 도구 설치 (이 체크아웃과 같은 소스를 쓰도록 경로로 설치)
cargo install --locked --path ../hyve/crates/hyve
cargo install --locked --path ../orbic/apps/orbic-cli
cargo install --locked --path apps/serge-cli

# 웹 번들 + 데브 서버 http://127.0.0.1:8080/ 과 orbic 백엔드 http://127.0.0.1:3000/v1 을 함께 실행
hyve dev --web
```

`/v1`은 백엔드로 프록시됩니다. 백엔드는 [`apps/serge-playground/Cargo.toml`](apps/serge-playground/Cargo.toml)의 `[package.metadata.orbic.server]`가 선언한 `playground-server`입니다. 소스를 저장하면 페이지는 다시 빌드되어 새로 고쳐지고, 백엔드는 다시 빌드되어 재기동됩니다. 백엔드 첫 빌드는 페이지보다 늦게 끝날 수 있어 그동안 `/v1` 호출은 `502`입니다. Ctrl-C로 모두 멈춥니다. 옵션 없이 `hyve dev`를 실행하면 같은 백엔드를 부르는 데스크톱 창도 함께 뜹니다. 레포를 갱신하면 도구도 다시 설치해야 합니다(`hyve`가 도구의 버전을 `Cargo.lock`과 맞춰 봅니다).

웹 빌드에는 Rust 타깃 `wasm32-unknown-unknown`과 `Cargo.lock`의 버전과 같은 `wasm-bindgen` CLI가 필요합니다. `hyve dev`로 띄우면 없는 것을 직접 설치합니다(`hyve` 0.1.2부터). 타깃은 `rustup target add`로, `wasm-bindgen-cli`는 Cargo 홈의 `hyve-tools` 폴더에 설치하고 PATH의 도구는 바꾸지 않습니다. `hyve dev --no-install`이나 `hyve build`는 설치하지 않고 설치 명령을 알립니다. 직접 설치하려면 `rustup target add wasm32-unknown-unknown`과 `cargo install wasm-bindgen-cli --version =0.2.130`입니다. 프록시 대상은 [`hyve.toml`](hyve.toml)의 `[serge] api_proxy`이고 `--api-proxy <URL>`로 바꿀 수 있습니다. 도구를 설치하지 않고 따로 띄우려면 터미널 두 개에서 `cargo run -p serge-playground --features server --bin playground-server`와 `cargo run -p serge-cli -- dev --web`을 실행합니다. 데스크톱 앱을 따로 띄운 백엔드에 붙이려면 `SERGE_API_URL=http://127.0.0.1:3000/v1 cargo run -p serge-playground`입니다.

화면: 카운터, 할 일 목록(입력·체크박스·키 있는 목록), 프로젝트 편집기(로그인 가드 → 데모 로그인), 저장된 프로젝트(`#[server]` 호출·서버 검증 오류·느린 호출 취소), 실시간 텔레메트리(`SharedRingBuf` → `Canvas`).

**Saved**를 열고 **Sign in**을 누르면 공용 데모 계정 `demo`의 서버 세션이 발급됩니다. 프로젝트 저장과 목록 조회는 Orbic 인증 가드를 거칩니다. 직접 실행하면 프로젝트가 `playground.sqlite`에 저장되고, `hyve dev`에서는 Orbic이 제공하는 로컬 SQLite 파일을 사용합니다.

**렌더러**: 데스크톱 창은 GPU(`wgpu`)를 먼저 쓰고, GPU를 쓸 수 없으면 CPU로 그립니다. 시작할 때 어느 쪽인지 한 줄 출력합니다. `HYPERISH_RENDER_BACKEND=cpu` 또는 `gpu`로 고를 수 있습니다(`gpu`를 골랐는데 실패하면 오류).

**프로토타입의 한계**: 웹은 소스 변경 시 상태를 보존하지 않고 새로 고칩니다. 원격 전송은 `http://`와 `https://`를 지원합니다(네이티브는 운영체제의 신뢰 저장소로 검증, 개발 서버의 자체 CA는 `RemoteTransport::root_certificates`로 지정). 진행 상황은 [`05-implementation-plan.md`](docs/05-implementation-plan.md) §4에 있습니다.

**테스트**:

```sh
cargo test --workspace                                   # 네이티브 헤드리스·CPU 스냅샷·CLI·데브 서버 (CLI 테스트가 웹 번들과 검색이 있는 사이트를 빌드하므로 위의 wasm 타깃과 wasm-bindgen CLI, `cargo install pagefind --version =1.6.0 --locked` 필요)
cargo test -p serge-playground --features server         # 실제 orbic 서버와 원격·인프로세스 호출
CHROMEDRIVER=/path/to/chromedriver cargo test -p serge-playground --features server --test backend web_ui_saves_projects_through_the_backend -- --ignored --exact   # Chrome으로 저장 후 SQLite 파일을 다시 열어 검증 (Python 3 필요)
CHROMEDRIVER=<chromedriver 경로> cargo test --target wasm32-unknown-unknown -p serge --test web   # 헤드리스 Chrome의 DOM
```

수직 통합을 위해 [`hyve`](https://github.com/hyperish/hyve)의 코어(`ref`)를 기준으로 구현합니다. 상위 범용 명세와 문서 상태 규칙(`확정` / `제안` / `미정`)은 [`hyperish/docs`](https://github.com/hyperish/docs)를 따릅니다.

## 문서 목록

| 번호 | 문서 | 내용 |
|---|---|---|
| 00 | [개요와 범위](docs/00-overview.md) | `serge`의 정체성(웹 DOM + 네이티브 GPU/CPU 통합), 레퍼런스, 네이티브 WebView 금지 및 `orbic`·일반 정적 호스트(제안)와의 역할 경계 |
| 01 | [DX 및 DSL 설계](docs/01-dx-and-dsl.md) | 단일 공통 proc macro UI DSL(QML/Slint + Dioxus `rsx!`), 컴포넌트 체이닝 조립, 로컬 개발 환경 |
| 02 | [아키텍처와 크레이트 구조](docs/02-architecture.md) | `apps/`, `crates/` 모노레포 구성, 공통 UI 코어와 Web(`serge-web-*`) / Native(`serge-native-*`) 크레이트 분담 |
| 03 | [파이프라인과 호환 어댑터](docs/03-adapters-and-pipeline.md) | Leptos형 DOM 파이프라인, GPUI/Rune형 GPU+CPU 폴백 파이프라인, `orbic` 프로덕션 서빙 핸드오프, 일반 정적 호스트용 정적 export(제안), 옵트인 웹뷰 어댑터 |
| 04 | [결정 기록](docs/04-open-questions.md) | `serge` 레포의 열린 항목과 확정된 계약 |
| 05 | [구현 계획](docs/05-implementation-plan.md) | Phase 1 작업 순서와 완료 기준, 상용 수준 폴리싱의 첫 단계(serge로 hyperish.co, 제안) |
