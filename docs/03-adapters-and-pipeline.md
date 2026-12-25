# 03. 파이프라인과 호환 어댑터 (serge)

> 타깃별 파이프라인 통합과 아래 v1 호환 계약은 **확정**입니다. 기존 단계별 제안과 구현 기록은 해당 절에 표시합니다. 기준일 2026-11-26. 2026-12-08의 정적 사이트 설계(§1.1의 스타일 모델·링크 활성화, §3.2~§3.6)는 제안이며, 사용자가 정한 것만 (확정, 2026-12-08)으로 표시합니다.

`serge`는 하나의 공통 반응형 뷰 트리(`serge-core` + `hyve-state`)로부터 **Web(DOM) 렌더링 파이프라인**과 **Native(GPU/CPU) 렌더링 파이프라인** 두 갈래의 실행 경로를 제공합니다.

## 1. 타깃별 렌더링 파이프라인

### 1.1 Web 타깃 파이프라인 (Leptos 레퍼런스)
1. **컴파일 타임 정적 분리 (`serge-macros`)**: 정적 HTML 골격 문자열과 동적 바인딩 지점(시그널, 이벤트, 슬롯)을 분리합니다.
   - **구현 (제안, 2026-11-25)**: 매크로는 HTML 문자열 대신 위젯 노드마다 그 자리를 뜻하는 `static`(`Site`, 같은 `ui!` 안에서 감싼 위젯의 자리를 부모로 가짐)과, 값마다 소스 리터럴인지(`Prop::Const`)를 방출합니다. 골격 HTML은 스타일이 런타임 테마로 정해지므로 웹 타깃이 그 자리의 첫 마운트 때 만들어 캐시합니다(41dea66 기준 `crates/serge-web-dom/src/lib.rs:572-579`). 아래 스타일 모델(제안, 2026-12-08)에서는 이 이유가 없어집니다.
   - <a id="style-model"></a>**스타일 모델과 골격 (제안, 2026-12-08)**: 테마 색은 토큰(`ThemeColor`)이고, 웹에서는 `var(--serge-…)`로, 투명도를 준 토큰은 `color-mix()`로 나갑니다(토큰은 `00-overview.md` §1). 위젯의 기본 스타일은 kind 클래스(`Kind::html()`의 `serge-text`·`serge-button` 등)의 규칙으로 나가고, inline `style`에는 앱이 덮어쓴 속성만 씁니다.
     - 변수 블록(라이트, `prefers-color-scheme: dark`, `[data-theme]`)과 기본 CSS·kind 클래스 규칙은 빌드 때 해시된 `serge.css`(`/assets/<sha256>/serge.css`)로 만들어 모든 페이지의 `<head>`에 링크합니다. wasm이 마운트 때 `<style>`을 주입하는 것은 링크가 없을 때의 대비책으로만 남깁니다.
     - 그래서 SSR과 CSR은 테마와 상관없이 같은 바이트를 내고, 하이드레이션은 `style`을 다시 쓰지 않습니다. JS가 없어도 스타일이 있고, OS의 라이트·다크를 CSS만으로 따릅니다.
     - 템플릿에 굽는 스타일도 덮어쓴 속성의 inline뿐이라 테마와 무관해집니다. 구운 값에는 소스 리터럴 말고도 `01-dx-and-dsl.md` "여러 마디 경로"의 항목 경로와 `web_asset!`이 있습니다. 구운 값이 모두 소스 리터럴인 자리는 이 절 1번이 처음 적은 대로 골격 HTML을 컴파일 때 만들 수 있게 됩니다. 항목 경로와 `asset!`의 값은 `ui!` 매크로가 알 수 없으므로, 그런 자리는 첫 마운트 때 만듭니다. 다만 매크로가 골격을 내도록 바꾸는 일은 이번 계획([`05-implementation-plan.md` §5](05-implementation-plan.md#polish-site))에 넣지 않았고, 그때까지는 첫 마운트 때 만드는 지금 방식을 씁니다.
     - 네이티브는 장면을 모을 때(§1.2의 3번) 토큰을 현재 테마의 색으로 풀므로, 테마가 바뀌면 다시 그리기만 하면 됩니다.
     - 2026-12-07의 `ThemeColor` 시제품에서는 타입 계층만 가져옵니다(확정, 2026-12-08). 그 시제품이 토큰을 구체 색으로 풀고 하이드레이션 때 다시 칠하던 방식은 쓰지 않습니다.
   - **지금 코드 (M2, 2026-12-14)**: 위 모델이 들어왔습니다.
     - 노드에는 kind 클래스와 `ui!`가 정한 속성의 선언만 있고(`serge_style::props_css`), 역할은 `var(--serge-…)`, 옅은 역할은 `color-mix()`로 나갑니다. kind 기본값은 `Kind::base_props`(`crates/serge-core/src/element.rs`)에서 만든 `serge.css`의 규칙입니다(`crates/serge-core/src/css.rs`).
     - `serge.css`는 변수 블록(라이트, `prefers-color-scheme: dark`, `[data-theme="light"|"dark"]`, `@media print`의 라이트), 문서용 기본 CSS(`box-sizing`, `overflow-wrap: anywhere`, `:focus-visible`, `100dvh`, 고정폭 글꼴의 한글 대체 글꼴), 모든 위젯 클래스의 기본 규칙(`min-width: 0`, `position: relative`), kind 규칙, `:hover`·`:focus` 같은 상호작용 규칙 순입니다. 프로덕션 빌드가 앱의 export v2 결과에서 받아(§3.3의 `stylesheet`) `/assets/<sha256>/serge.css`로 쓰고, 모든 페이지(`static` 포함)의 `</head>` 앞에 `<link rel="stylesheet" id="serge-style">`와 `<meta name="color-scheme" content="light dark">`를 넣습니다(`crates/serge-web-dev/src/production.rs`). wasm은 `#serge-style`이 없을 때만 같은 글을 `<style>`로 주입합니다(dev 서버, exporter가 없는 CSR 앱, v1로 답하는 이전 serge의 앱).
     - 같은 바이트를 위해 SSR은 속성을 DOM이 받는 순서로 쓰고(템플릿에 드는 것 먼저, `serge_core::shape::in_template`), DOM이 반응 영역에 두는 주석 표시(`<!--region-->`, `<!--for-->`, `<!--item-->`)도 씁니다. 하이드레이션은 서버의 표시를 지우고 마운트가 같은 자리에 새로 두며, `style`은 값이 다를 때만 씁니다. 입력의 값과 체크 상태는 DOM도 속성으로 함께 써서 서버 HTML과 같게 직렬화됩니다.
     - 구운 값은 소스 리터럴과 여러 마디 경로입니다(`01-dx-and-dsl.md` "여러 마디 경로"). 골격 HTML은 지금처럼 첫 마운트 때 만듭니다.
2. **클라이언트 DOM 마운트 및 수술적 패칭 (`serge-web-dom`)**: 최초 마운트 시 `<template>` 노드를 `cloneNode(true)`로 복제하고, 시그널 변경 시 가상 DOM 전체 비교 없이 해당 DOM 텍스트·속성만 즉시 갱신합니다.
   - **Phase 1 프로토타입 (2026-11-25)**: 동적 프로퍼티마다 효과 하나로 그 텍스트·속성만 갱신하고, `if` 영역과 키 있는 `for` 목록은 주석 마커 사이에서 갱신합니다(값이 같은 항목은 DOM 노드를 옮김). 스타일은 `serge-style`이 낸 인라인 선언과 테마 CSS 변수였고, 위 [스타일 모델](#style-model)로 바뀌었습니다(M2, 2026-12-14).
   - **템플릿 복제 (제안, 2026-11-25)**: `ui!`에 적힌 위젯은 자리마다 템플릿 하나를 둡니다. 템플릿은 그 자리에서 처음 만든 위젯으로 만든 분리된 원본 노드로, 소스 리터럴인 스타일·속성·`web::` 속성을 굽고, 같은 `ui!` 안에 바로 적힌 자식 위젯을 중첩해 담고, 그 밖의 자식(`if`·`for`·`{expr}`·컴포넌트) 자리에는 빈 주석을 둡니다. 이후 그 자리의 위젯은 원본을 `cloneNode(true)`로 복제한 뒤 구워지지 않은 프로퍼티·핸들러·자식만 채웁니다. 입력의 값과 체크 상태처럼 HTML 속성이 아니라 살아 있는 프로퍼티인 값은 굽지 않습니다. 코드로 만든 위젯(자리 없음)은 DOM 호출로 만듭니다. `for` 목록 항목은 항목 수와 상관없이 원소 생성 없이 복제됩니다(100행 목록: 원소 생성 6번, 복제 101번, `crates/serge/tests/web.rs`).
3. **스트리밍 SSR & Hydration (`serge-web-ssr`)**: `orbic` 백엔드와 결합 시 비동기 리소스가 준비되는 대로 HTML 청크와 직렬화된 상태(`hyve-serde`)를 스트리밍하고 클라이언트에서 이벤트·시그널만 복원합니다.
   - <a id="link-href"></a>**링크 대상 (제안, 2026-12-02)**: `Link`의 `to`는 앱 라우트입니다. 웹 타깃에서 서버 HTML과 DOM은 같은 함수 `serge_core::link_href`로 `<a>`의 `href`를 정하므로, 하이드레이션 전후의 값이 같습니다. 스킴은 브라우저와 같게 [WHATWG URL 파서](https://url.spec.whatwg.org/#concept-basic-url-parser)대로 읽습니다. 앞뒤의 C0 제어 문자와 공백(U+0000~U+0020)을 떼고 탭·LF·CR(U+0009·U+000A·U+000D)을 모두 지운 뒤, ASCII 영문자로 시작해 영숫자·`+`·`-`·`.`만 이어지다 `:`를 만나면 그 앞이 스킴입니다(대소문자 무시). 스킴이 없는 값(`notes/1`, `about`, `/projects/7?tab=a`, `?tab=a`, `#top`)과 `http`·`https`·`mailto`·`tel` 스킴만 `href`가 되고, 정리한 그 값이 그대로 나갑니다. 그 밖의 스킴(`javascript:`·`data:`·`vbscript:`·`blob:`·`file:` 등)은 `href` 없이 그리며 DOM은 있던 `href`를 지웁니다. 그 링크는 활성화해도 아무 주소도 열지 않고, 값이 데이터에서 올 수 있으므로 오류나 패닉은 내지 않습니다. 거부 목록이 아니라 허용 목록인 이유는, 하이드레이션 전의 클릭처럼 앱이 가로채지 못하는 활성화에서는 브라우저가 `href`를 그대로 따르고, 모르는 스킴은 운영체제에 등록된 프로토콜 처리기를 띄울 수 있어 이름을 나열해서는 닫히지 않기 때문입니다. 브라우저처럼 `a:b`나 `localhost:3000/x`도 스킴이 있는 값이므로, 상대 경로로 쓰려면 `./a:b`처럼 적습니다. 하이드레이션 뒤 어느 클릭을 라우터가 처리하는지는 아래 링크 활성화(제안, 2026-12-08)가 정합니다(2026-12-02에는 "수정키 없는 클릭은 하이드레이션 뒤 라우터가 처리하므로, 외부 주소로의 이동은 이 계약 밖"으로 두었음). 네이티브 타깃은 `to`를 접근성 트리의 링크 URL(AccessKit `set_url`)에 그대로 넘기며 이 `href` 판정을 쓰지 않습니다. `to`를 라우터로 보낼지는 아래 링크 활성화가 정합니다(2026-12-02에는 `to`를 "라우터와 접근성 트리의 링크 URL"에 넘긴다고 두었음).
   - <a id="link-activation"></a>**링크 활성화 (제안, 2026-12-08)**: 하이드레이션 뒤 DOM은 아래를 모두 만족하는 클릭만 기본 동작을 막고 라우터로 보냅니다.
     - 수정키(Ctrl·Meta·Shift·Alt)가 없는 왼쪽 버튼 클릭이고, 링크에 `target`이나 `download`가 없습니다. Alt(macOS의 Option)+클릭은 브라우저가 링크 대상을 내려받는 동작이라 막지 않습니다.
     - `href`가 `#`를 담지 않습니다. 라우터는 주소의 조각(`#…`)을 읽지 않으므로, 조각이 있는 주소는 브라우저가 이동합니다.
     - `href`가 문서와 같은 출처의 경로이고, 클라이언트 라우터가 그 경로를 그립니다. 곧 `static`이 아닌 라우트(`hydrate`·`csr`, Cargo `ssr` 목록의 패턴)에 맞습니다([§3.2](#route-delivery)). 파라미터가 있는 `hydrate` 패턴은 나열한 경로만 여기에 듭니다. 나열 밖의 경로는 정적 페이지가 없어 not-found이므로, 브라우저가 불러 서버의 404를 받게 합니다. not-found 라우트로 그리게 되는 경로는 여기에 들지 않습니다.

     그 밖의 클릭은 막지 않아 브라우저가 처리합니다. 외부 주소(`https://…`), `mailto:`·`tel:`, 같은 문서의 `#anchor`는 브라우저에 맡깁니다. 클라이언트가 그리지 않는 같은 출처의 경로(`static` 라우트, 없는 경로)는 브라우저가 문서를 새로 불러 이동합니다. 코드에서 부른 이동(`navigate`)도 클라이언트가 그리지 않는 경로면 같은 브라우저 이동을 합니다. 하이드레이션 전의 클릭은 지금처럼 브라우저가 `href`를 따르므로, 클라이언트가 그리지 않는 링크는 하이드레이션 전후의 결과가 같습니다.

     네이티브에서는 `to`가 `http`·`https` 주소면 OS의 기본 브라우저로 열고, 앱 경로면 라우터로 보냅니다. `mailto:`·`tel:`을 OS 처리기로 넘기는 것은 이번 단계에 넣지 않습니다.
   - **지금 코드 (2026-12-14, 구현)**: 위 규칙대로입니다. 라우터의 `Router::draws(주소)`가 그 클라이언트의 라우트(또는 `.root(..)` 화면)가 주소를 그리는지 답하고, 화면을 고르는 것과 같은 함수(`resolve`)를 씁니다(`crates/serge-router/src/lib.rs`). 웹의 클릭 처리는 앵커의 `href`를 문서 주소로 풀어 출처를 비교하고, 맞을 때만 기본 동작을 막고 그 경로와 쿼리를 라우터로 보냅니다(`crates/serge-web-dom/src/lib.rs`의 `routed_click`). `navigate`는 `History::destination`이 정한 곳으로 갑니다. 웹(`BrowserHistory`)은 클라이언트가 그리지 않는 같은 출처의 경로를 `location.assign`으로 새 문서로 불러오고, 바깥 주소는 `link_href`가 허용한 값만 `location.assign`합니다. 페이지를 불러올 때와 `popstate`는 문서 이동을 하지 않고 지금처럼 화면을 그립니다. 네이티브는 `http`·`https`를 `serge_core::open_url`로 넘기고, 데스크톱 플랫폼이 그것을 `webbrowser`로 OS의 기본 브라우저에 엽니다(`crates/serge-platform-desktop/src/lib.rs`의 `install_url_opener`). `Headless`는 열지 않고 기록합니다(`Headless::opened_urls`). 그 밖의 스킴과 `#…`만 있는 값은 네이티브에서 아무것도 하지 않습니다. 시험: 수정키·버튼·`target`·`download`·다른 출처·`mailto:`·`#`·그리지 않는 경로는 막지 않고 평범한 클릭만 라우터로 가는 것(`crates/serge/tests/web.rs`의 `only_plain_clicks_on_drawn_same_origin_paths_go_to_the_router`, 헤드리스 Chrome), 네이티브의 링크와 `navigate`(`crates/serge/tests/app.rs`). 41dea66에서는 `href`가 있는 링크의 Ctrl·Meta·Shift가 없는 왼쪽 클릭을 모두 라우터로 보내(Alt는 보지 않음) 외부 주소와 `#anchor`가 `No screen for …`으로 그려졌고, 네이티브는 모든 `to`를 라우터로 보냈습니다.

### 1.2 Native 타깃 파이프라인 (GPUI & `anomalyco/rune` 레퍼런스)
1. **반응형 더티 마킹 (`hyve-state` 연동)**: 터치·마우스·키보드 입력이나 상태 변경 시 해당 시그널을 구독하는 네이티브 뷰 서브트리만 더티(dirty)로 표시됩니다.
2. **레이아웃 & 텍스트 셰이핑 (`serge-native-layout`, `serge-native-text`)**: 변경된 서브트리의 레이아웃 제약을 계산하고 글리프 런을 셰이핑·캐싱합니다.
3. **`ScenePrimitive` 수집 (`serge-core`)**: 배경, 테두리, 그림자, 벡터 패스, 글리프 런, 외부 3D/GPU 텍스처 서피스를 클립 계층에 맞춰 정렬된 `ScenePrimitive` 배치로 뽑아냅니다.
4. **GPU 실행 또는 CPU 폴백 (`serge-native-gpu` / `serge-native-cpu`)**:
   - **기본 경로 (`serge-native-gpu`)**: 인스턴스 버퍼와 아틀라스를 통해 최소 드로우콜로 GPU에서 120fps 합성.
   - **필수 폴백 경로 (`serge-native-cpu`)**: GPU 초기화 실패, 가상 디스플레이, 헤드리스 CI 테스트 환경에서 SIMD 최적화된 CPU 래스터라이저가 동일한 `ScenePrimitive`를 픽셀 버퍼에 렌더링.
   - **Phase 1 프로토타입 (2026-11-25)**: 유지 트리와 입력은 `serge-native`, 창은 `winit`, CPU 프레임 표시는 `softbuffer`입니다. 정책 함수(`choose_backend`)는 환경 변수 값·헤드리스 여부·디바이스 생성 결과만으로 정해지는 순수 함수로 테스트합니다.
   - **GPU 경로 (제안, 2026-11-25)**: `serge-native-gpu`가 `wgpu`로 한 프레임을 **인스턴스 버퍼 하나·파이프라인 하나·드로우콜 하나**로 그립니다. 인스턴스마다 종류(채움·테두리·글리프·컬러 글리프·경로), 사각형, 색, 클립 사각형을 싣고, 클립은 셰이더에서 커버리지로 곱하므로 클립이 바뀌어도 드로우콜이 나뉘지 않습니다. 사각형과 테두리는 셰이더의 거리 함수로 안티에일리어싱합니다. 글리프와 경로(`Line`·`Polygon`)는 CPU 경로와 같은 `vello_cpu`로 커버리지 마스크를 만들어 아틀라스에 올립니다(글리프 아틀라스는 글꼴·글리프·크기·배율·1/64 px로 양자화한 소수 위치를 키로 한 캐시, 경로 아틀라스는 프레임마다). 같은 래스터라이저·변환을 정수 픽셀만큼 옮겨 쓰므로 글리프와 경로는 CPU 결과와 구조적으로 같습니다. 경로의 GPU 래스터화는 Phase 2입니다. 색 공간은 CPU 경로와 같이 sRGB 인코딩 값에 사전 곱셈 알파로 섞습니다(sRGB가 아닌 렌더 타깃).
   - **렌더러 대칭의 허용 오차 (제안, 2026-11-25, 비교 전에 고정)**: 같은 `ScenePrimitive`를 같은 크기·배율로 그린 두 프레임에서 픽셀마다 RGBA 채널 차의 최댓값 `d`(0~255)를 잽니다. **`d`의 평균이 0.5 이하**이고 **`d > 32`인 픽셀이 전체의 0.1% 이하**면 일치로 봅니다. 차이가 남는 곳은 둥근 모서리(거리 함수 대 해석적 면적)와 반투명 합성의 반올림, 클립 경계뿐이라는 가정에서 정한 값이며, 넘으면 구현을 고칩니다.
   - **전환 정책 (확정, 2026-11-24)**: GPU 디바이스를 만들지 못하면 자동으로 CPU 경로로 전환합니다. 환경 변수 `HYPERISH_RENDER_BACKEND`에 `cpu` 또는 `gpu`를 명시할 수 있고, `gpu`를 명시했는데 실패하면 폴백하지 않고 오류를 냅니다. 헤드리스 테스트는 CPU 경로를 씁니다. 명시한 환경 변수가 항상 우선하고, 변수가 없을 때만 헤드리스 테스트의 CPU 기본값과 자동 전환이 적용됩니다. 가상 디스플레이는 따로 감지하지 않고 디바이스 생성 실패로 다룹니다. 외부 뷰포트를 연결한 뒤 실행 중 디바이스를 잃는 경우는 [뷰포트 v1](#viewport-v1)의 전환 규칙을 따릅니다.

<a id="viewport-v1"></a>

### 1.3 외부 뷰포트 v1 (확정, 2026-11-26)

| 경계 | 생산자와 소비자의 계약 |
|---|---|
| 네이티브 GPU | Serge가 `Device`, `Queue`, 색 타깃과 프레임 인코더를 소유합니다. 생산자(Opale 등)는 준비 시 같은 디바이스에서 리소스를 만들고, 그릴 때 호스트가 빌려 준 `&TextureView`와 `&mut CommandEncoder`에 패스를 기록합니다. 생산 패스를 끝낸 다음 호스트가 같은 텍스처를 샘플링해 해당 장면 순서·클립·불투명도로 합성하고 한 큐에 제출합니다. 프레임마다 CPU로 읽거나 디바이스 전체를 기다릴 필요가 없습니다. |
| 장면·수명 | `ScenePrimitive::ExternalTexture`에는 슬롯 ID·세대·논리 좌표의 목적 사각형만 담습니다. GPU 뷰와 버퍼는 렌더러 레지스트리가 보관합니다. 크기 변경·언마운트·디바이스 상실 시 세대를 올립니다. 과거 세대는 그리지 않고 새 프레임을 요청합니다. 제출한 옛 리소스는 해당 제출 완료까지 유지합니다. 이미 상실한 디바이스는 완료 신호를 기다리지 않고 해당 세대 전체를 폐기합니다. 이 핸들은 로컬 전용이며 IPC·공유 링에 직렬화하지 않습니다. |
| 픽셀 | 논리 크기 × 디바이스 배율을 가장 가까운 물리 픽셀로 반올림합니다. 한 축이라도 0이면 할당·그리기를 쉽니다. 네이티브 출력은 2D, 한 레이어·한 밉·단일 샘플의 `Rgba8Unorm`, `RENDER_ATTACHMENT \| TEXTURE_BINDING`입니다. 좌상단 원점, sRGB로 인코딩한 RGB에 알파를 사전 곱한 값, 선형 알파를 사용합니다. 선형 장면이나 MSAA를 쓰는 생산자는 전달 전에 변환·리졸브합니다. 기존 CPU·GPU UI의 블렌딩 규칙과 같습니다. |
| CPU | 같은 슬롯·크기·세대로 패딩 없는 행 우선 RGBA8 픽셀(행 길이 `width × 4`)을 받습니다. 호스트가 크기와 버퍼 길이를 확인합니다. CPU 프레임을 제공할 수 없는 생산자는 앱이 지정한 대체 뷰를 표시합니다. 기본 대체 뷰는 해당 슬롯의 배경과 접근 가능한 “뷰포트 사용 불가” 상태입니다. 나머지 UI와 입력은 계속 동작합니다. |
| 웹 | Serge가 전용 `<canvas>`와 레이아웃·포커스를 소유합니다. 생산자는 이 캔버스의 WebGPU 컨텍스트를 선호 포맷, sRGB, `premultiplied`로 구성하고 프레임마다 현재 텍스처를 얻습니다. CSS 크기와 물리 backing 크기를 함께 갱신합니다. DOM 오버레이가 먼저 입력을 받고, 캔버스 입력은 슬롯의 로컬 물리 좌표로 전달합니다. WebGPU가 없거나 디바이스를 잃으면 세대를 폐기하고 새 캔버스의 2D 컨텍스트에 CPU 프레임을 표시합니다(2D 업로드 시 straight RGBA로 변환). 언마운트는 프레임 콜백·관찰자·이벤트 리스너와 컨텍스트를 해제합니다. |

v1은 네이티브에서 단일 디바이스를 공유하고 웹에서는 DOM 합성을 사용합니다. IOSurface·DXGI·dma-buf·AHardwareBuffer로 다른 프로세스/디바이스의 메모리를 가져오는 경로는 플랫폼별 동기화와 소유권 계약이 추가로 필요해 v1에서 제외합니다. 네이티브 장치 상실 시 기본 모드는 CPU로 전환하고, 명시한 `gpu` 모드는 오류를 보고합니다. `serge::viewport::Viewport`는 마운트마다 독립 슬롯을 만들고 `ScenePrimitive::ExternalTexture`로 합성합니다. CPU 생산자와 네이티브 `GpuViewport` 또는 브라우저 `WebViewport::webgpu`를 등록할 수 있습니다. [현재 장면 타입](../crates/serge-core/src/paint.rs) · [wgpu 큐](https://docs.rs/wgpu/30.0.2/wgpu/struct.Queue.html#method.submit) · [WebGPU 리소스와 디바이스](https://www.w3.org/TR/webgpu/#abstract-opdef-valid-to-use-with) · [캔버스 컨텍스트 수명](https://www.w3.org/TR/webgpu/#canvas-rendering)

Metal 인수는 두 생산자 패스를 같은 인코더에 기록하고 클립, 반투명 겹침, 위에 놓인 일반 UI, 리사이즈·언마운트 뒤 과거 키를 CPU 픽셀과 대조합니다. Chrome 인수는 실제 WebGPU 텍스처에서 색을 읽고 기기 상실과 CSS 크기 변경 후 2D 폴백의 픽셀과 backing 크기를 확인합니다. [네이티브 합성 테스트](../crates/serge-native-gpu/tests/viewports.rs) · [브라우저 테스트](../crates/serge/tests/web.rs)


**Tier 2 멀티프로세스.** [패밀리 코어 계약](https://github.com/hyperish/docs/blob/main/docs/02-core-contracts.md)은 GPU 리소스를 OS 핸들로 전달합니다. 이 경로는 Opale 뷰포트 v1의 지원 대상에서 분리한 플랫폼 어댑터입니다. 아래는 해당 어댑터의 리소스와 동기화 접점입니다.

| 플랫폼 | 메모리와 동기화 접점 |
|---|---|
| Apple | IOSurface와 프로세스 간 공유 가능한 Metal 이벤트 및 단조 증가 값. [IOSurface](https://developer.apple.com/documentation/iosurface) · [MTLSharedEvent](https://developer.apple.com/documentation/metal/mtlsharedevent) |
| Windows D3D12 | 같은 어댑터에서 열 수 있는 공유 리소스와 공유 fence 핸들·값. [CreateSharedHandle](https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-id3d12device-createsharedhandle) |
| Linux | dma-buf FD와 포맷·modifier·plane별 offset/stride, 명시적 acquire/release sync-file FD. [커널 dma-buf](https://docs.kernel.org/driver-api/dma-buf.html) |
| Android | AHardwareBuffer와 네이티브 acquire/release fence FD. [Android NDK 하드웨어 버퍼](https://developer.android.com/ndk/reference/group/a-hardware-buffer) · [네이티브 fence](https://registry.khronos.org/EGL/extensions/ANDROID/EGL_ANDROID_native_fence_sync.txt) |

양쪽이 형식·디바이스 호환성과 동기화 기능을 확인한 경우에만 해당 경로를 엽니다. 실제 핸들은 OS 전송으로 넘기고 제어 프레임에는 슬롯·세대·프레임 순번과 메타데이터만 싣습니다. 생산 완료 신호 뒤에만 읽고 소비 완료 신호 뒤에만 같은 버퍼를 덮어씁니다. 연결 종료·세대 교체 시 각 프로세스가 소유한 핸들을 닫습니다. 기능·권한·동기화 계약을 충족하지 못하면 CPU 슬롯으로 전환합니다. 플랫폼별 수입·동기화는 실제 두 프로세스에서 확인해야 합니다.

## 2. 호환 어댑터 및 플랫폼 바인딩

| 분류 | 크레이트 / 접점 | 역할 및 준수 계약 |
|---|---|---|
| **Web DOM & 적응형 UI** | `serge-web-dom`, `serge-web-ionic` | 모든 DOM/Web API 표현·출력 및 Ionic 레퍼런스 기반 모바일·데스크톱 적응형 웹 컴포넌트 |
| **Web 로컬 데브 서버** | `serge-web-dev` (`hyve dev`) | 최소 **CRA(Create React App) 수준**의 내장 데브 서버·WASM 번들링·상태 보존 HMR. 프로덕션 출력으로 `orbic`이 읽는 번들(§3)과, 일반 정적 호스트용 정적 export 폴더(§3.6, 제안, 2026-12-08)를 만듦 |
| **Native 데스크톱 어댑터** | `serge-platform-desktop` | macOS/Windows/Linux 멀티 윈도우·네이티브 메뉴바/MenuBarExtra·트레이·단축키·VSync·IME·독/작업표시줄 진행률 연동 |
| **Native iOS / Android 어댑터** | `serge-platform-ios`, `serge-platform-android` | `CADisplayLink`/`Choreographer` 프레임 동기화, Safe Area·키보드 회피, Android PiP·폴더블 힌지(Posture) 연동. **iOS Dynamic Island/WidgetKit(`#[ios::live_activity]`) 및 Android 위젯/Ongoing Notification**은 OS 제약상 커스텀 GPU 렌더링 대신 `hyve build` 시점의 정적 `ui!` 서브셋 → SwiftUI/Glance 코드젠 브리지로 동작 |
| **Native HW · SW · Alert SDK** | `serge-native-sys` | `serge::hw`(센서 링 버퍼/시그널, 카메라 `ExternalTexture` 제로카피, 마이크 링 버퍼, 생체인증, 펜슬/햅틱, BLE) 및 `serge::sys`(OS 네이티브 Alert/ActionSheet/권한 팝업, 파일 피커, Keychain, 공유 시트, 백그라운드 태스크, `AccessKit` 접근성) |
| **3-Tier 통신 어댑터** | `serge-adapter-client` | ① **Tier 1 인프로세스**(`Signal<T>` + Lock-Free `SharedRingBuf`), ② **Tier 2 로컬 IPC**(OS `shm`/`mmap` Shared Ring Buffer — `#[repr(C)]` POD·찢어짐 방지 스냅샷·App Group 샌드박스 준수 + Unix Socket/Named Pipe `hyve-serde` 바이너리 RPC), ③ **Tier 3 원격 서버**(Dual-Rail: 고속 레일은 `hyve-serde` 바이너리를 HTTP 본문·WebTransport로 나르고 차단 시 같은 프레임을 WS로 운반, 표준 레일은 HTTP/JSON+WS. `?ticket=` 핸드셰이크 및 폴백 `seq` 연속 복구) 통합 실행 및 뷰 언마운트 시 구조적 취소 전파 |
| **옵트인 웹뷰 어댑터** | `serge-adapter-webview` | 네이티브 UI는 기본적으로 웹뷰를 절대 쓰지 않으나, 네이티브 앱 일부 슬롯에 웹 화면을 띄워야 할 때 **같은 레포의 `serge-web-dom` 산출물을 네이티브 웹뷰 서피스로 마운트하고 `hyve-serde` IPC로 상태를 동기화하는 내부 옵트인 어댑터** |
| **프로덕션 웹 서빙 접점** | `orbic::orbic-adapter-serge`, 일반 정적 호스트 | 서버가 있는 앱의 프로덕션 서빙 및 SSR 호스팅은 `orbic`이 담당 (§3 참조). 서버 없이 공개 라우트만 있는 앱(예: hyperish.co)은 정적 export 폴더를 일반 정적 호스트(Cloudflare Pages 등)가 서빙 (§3.6, 제안, 2026-12-08). 어느 쪽이든 `serge`는 출력만 만들고 서빙하지 않음 |

### 2.1 `serge-adapter-client`의 Phase 1 범위 (제안, 2026-11-24)

- **Tier 1 인프로세스**: 시그널과 `SharedRingBuf` 연결에 더해, `hyve-api`의 전송 트레이트를 구현한 인프로세스 전송(`orbic`이 제공)을 그대로 받아 쓸 수 있습니다. `serge`는 `orbic`에 의존하지 않고 트레이트만 봅니다.
- **Tier 3 원격 요청-응답**: `hyve/docs/03-adapters-and-pipeline.md` §3의 전송 계약을 구현한 원격 전송입니다. 기준 URL(출처와 경로 접두어)과 레일 고정 여부를 설정으로 받습니다.
- **자격 증명**: 웹에서는 브라우저가 세션 쿠키를 보내도록 요청하고, 앱이 세션 응답에서 받은 CSRF 토큰을 전송에 설정하면 상태를 바꾸는 호출에 `X-CSRF-Token`으로 붙입니다. 네이티브에서는 앱이 설정한 `Bearer` 토큰을 붙입니다. Phase 1의 전송은 받은 토큰을 메모리에만 두고, 토큰을 어디에 보관할지는 앱이 정합니다. OS 보안 저장소 연동은 `serge-native-sys`와 함께 Phase 2에 옵니다. 로그인 화면과 세션을 얻는 호출은 앱이 만듭니다.
- **개발 서버**: 웹 번들은 `serge-web-dev`가, API는 `orbic` 개발 서버가 서빙하므로 출처가 다릅니다. `serge-web-dev`는 `hyve.toml`의 `[serge] api_proxy`에 적은 경로 접두어를 백엔드로 프록시해 브라우저에서는 같은 출처로 보이게 합니다.
  - **형식 (제안, 2026-11-25)**: `api_proxy = "http://127.0.0.1:3000/v1"`처럼 URL 하나이고, 그 경로(`/v1`)가 프록시할 접두어입니다(경로가 없으면 `/v1`). `hyve-serge dev --api-proxy <URL>`이 설정보다 우선합니다. 백엔드에 닿지 못하면 `502`와 이유를 돌려줍니다.
- **구현 세부 (제안, 2026-11-25)**: 원격 전송은 `RemoteTransport::new(기준 URL)`이고 `.rail(..)`, `.bearer(..)`, `.csrf_token(..)`, `.header(..)`, `.root_certificates(..)`로 설정합니다. 고속 레일이 `415`를 받으면 그 호출을 표준 레일로 한 번 다시 보냅니다. 네이티브는 `serge`의 `tokio` 런타임에서 `hyper`로 보내고, `https://`는 `rustls`(암호 구현은 `ring`을 명시적으로 넘겨 프로세스 기본값에 기대지 않음)로 보냅니다. 서버 인증서는 운영체제의 신뢰 저장소로 검증하고(`rustls-platform-verifier`), `.root_certificates(PEM)`를 주면 그 CA만 신뢰합니다(개발 서버의 자체 CA). 인증서 검증을 끄는 옵션은 두지 않습니다. 인증서 오류는 `transport_unavailable`이고 표준 레일로 다시 보내지 않습니다. `http://`는 TLS를 쓰지 않습니다(2026-11-25). 웹은 `fetch`와 `AbortController`로 보내며 `credentials: include`로 세션 쿠키를 함께 보냅니다. 뷰가 언마운트되거나 호출의 토큰이 취소되면 요청을 끊고 `cancelled` 오류를 돌려줍니다. `SharedRingBuf`는 `hyve-core`의 락 없는 링(슬롯마다 시퀀스 락, 쓰는 쪽은 읽는 쪽을 기다리지 않음)을 감싸고 캔버스용 `FrameSource`를 더한 것이며, 샘플은 `#[repr(C)]` POD(`Pod + Zeroable`)입니다. `read_latest_snapshot`이 찢어지지 않은 최신 샘플을 복사합니다. 사용자는 `#[derive(serge::bytemuck::Pod, serge::bytemuck::Zeroable)]`과 `#[bytemuck(crate = "serge::bytemuck")]`로 샘플 타입을 만들어, 원본 크레이트를 직접 참조하지 않습니다(2026-11-25).

`serge`의 `shm` 피처를 켜고 `SharedRingBuf::<Sample>::new_shared(capacity, layout_id)`로 프로세스 간 링을 만듭니다. 송신자는 앱 전용 Unix 소켓으로 `ring.send(&socket)`을 호출하고 수신자는 같은 레이아웃 ID로 `SharedRingBuf::<Sample>::receive(&socket, layout_id)`를 호출합니다. Linux는 크기가 봉인된 memfd, macOS는 이름을 즉시 해제한 POSIX 공유 메모리를 사용합니다. 고정 크기·소유 UID·접근 모드·POD 크기와 정렬을 검사합니다. 독자는 프레임에서 공유 리비전을 읽어 다른 프로세스가 발행한 샘플로 캔버스를 갱신합니다. 버퍼는 마지막 디스크립터와 매핑이 닫힐 때 해제됩니다. [캔버스 통합](../crates/serge-adapter-client/src/ring.rs)

`ipc` 피처의 `RemoteTransport::local(endpoint, "/v1")`는 같은 사용자의 Unix 소켓이나 Windows 명명된 파이프로 서버 함수를 호출합니다. 서버는 `orbic::ipc::Listener::bind(endpoint)`를 `orbic::serve`에 넘깁니다. 두 레일의 직렬화, 가드, 요청 ID와 취소는 기존 HTTP/1.1 어댑터를 거칩니다. Unix에서는 사용자 소유 전용 디렉터리와 커널 피어 UID를 확인하고 Windows에서는 현재 사용자 SID로 파이프 ACL을 만들고 연결에서 서버의 SID를 확인합니다. 플레이그라운드는 양 프로세스에 같은 `SERGE_PLAYGROUND_IPC`를 주면 이 경로를 사용합니다. [별도 프로세스 RPC 테스트](../apps/serge-playground/tests/local_rpc.rs)


- **도구 단계**: `hyve dev`와 `hyve build`가 호출하는 웹 번들링·개발 서버·네이티브 실행은 `serge`가 제공하는 `hyve-serge` 실행 파일의 단계입니다(`hyve/docs/01-dx-and-dsl.md` §2).
  - **함께 띄우기 (제안, 2026-11-25)**: `hyve dev`는 `hyve-serge dev`와 `hyve-orbic dev`(패키지가 `[package.metadata.orbic.server]`로 선언한 백엔드를 빌드·실행하고 소스 변경 시 재기동, `orbic/docs/01-dx-and-dsl.md` §3)를 동시에 띄우고, 표준 입력 파이프가 닫히면 둘 다 자기가 띄운 서버와 창을 정리하고 끝납니다(진행 중이던 `cargo build`는 끝까지 돎). 어느 쪽이든 끝나면(예: 창을 닫음) 개발 세션이 끝나므로, `hyve-serge stages`는 앱(`[package.metadata.serge] web = true`)이 있을 때만 `dev`를 답합니다. `hyve-serge`는 네이티브 앱을 `cargo build`한 뒤 만들어진 실행 파일을 직접 실행해(`cargo run`을 거치지 않음) 멈출 때 창이 남지 않습니다. 웹 데브 서버는 백엔드 없이도 뜨고, 백엔드가 아직 없으면 프록시가 `502`를 돌려줍니다.
  - **풀스택 패키지의 `ui` 피처 (제안, 2026-12-05)**: 풀스택 패키지는 `serge`를 기본 피처 `ui`의 선택적 의존성으로 두고, 서버 선언(`[package.metadata.orbic.server]`)에 `default-features = false`를 적어 서버 빌드에서 serge를 뺍니다(`orbic/docs/01-dx-and-dsl.md` §3). `hyve-serge`는 앱을 serge 의존성이 아니라 `[package.metadata.serge]`의 `web`·`desktop`으로 찾습니다. 페이지(`wasm32`), 내보내기 바이너리, 데스크톱 빌드의 `cargo build`에는 `--features`만 더하고 `--no-default-features`는 넘기지 않으므로, 이 빌드들에서는 `ui`가 켜져 serge가 들어갑니다. 네이티브 핫패치(`hyve.toml`의 `[serge] native_hotpatch = true`)는 `dx`(dioxus-cli 0.7.10)로 빌드하고, `dx`는 `cargo`에 늘 `--no-default-features`를 넘깁니다. 대신 `dx`가 `--no-default-features`를 받지 않았으면 패키지의 기본 피처 가운데 dioxus 렌더러(`dioxus/web`·`dioxus/desktop`·`dioxus/mobile`·`dioxus/native`·`dioxus/liveview`·`dioxus/server`)를 직접 또는 자기 피처 목록으로 켜는 것만 빼고 `--features`로 다시 켭니다. `hyve-serge`는 `dx`에 `--no-default-features`를 넘기지 않고 `ui`(`dep:serge`)는 dioxus 렌더러를 켜지 않으므로, 이 경로에서도 `ui`가 켜집니다(dioxus-cli 0.7.10의 `src/build/request.rs` 686행·1675행, `src/build/renderer.rs`의 `rendererless_features`, `src/platform.rs`의 `autodetect_from_cargo_feature`). [웹 빌드](../crates/serge-web-dev/src/bundle.rs) · [앱 찾기](../crates/serge-web-dev/src/workspace.rs) · [핫패치 빌드](../apps/serge-cli/src/hotpatch/mod.rs)

<a id="bundle-v1"></a>

## 3. 프로덕션 번들과 서빙 v1 (Phase 2 설계 확정, 2026-11-26)

`hyve-serge build`가 프로덕션 번들 루트에 UTF-8 JSON `serge-bundle.json`을 씁니다. 번들을 서빙하는 호스트는 이 파일과 산출물만 읽습니다. 매니페스트를 읽지 않는 일반 정적 호스트(Cloudflare Pages, nginx 등)는 URL과 페이지 파일의 대응을 모르므로, 그런 호스트에 여러 페이지 사이트를 올릴 때는 번들을 바꿔 쓴 정적 export 폴더를 씁니다(§3.6, 제안, 2026-12-08). SSR을 사용하는 호스트는 `serge-web-ssr`의 트레이트도 링크합니다. 개발 서버는 `build_web`으로 소스 번들을 만듭니다. 프로덕션 빌드는 해시 에셋과 빌드별 페이지를 검증한 뒤 매니페스트를 원자적으로 교체합니다. [현재 Bundle](../crates/serge-web-dev/src/bundle.rs)

**파일 권한 (제안, 2026-12-08)**: 프로덕션 빌드가 쓰는 파일(에셋, 페이지, `index.html`, `serge-bundle.json`)은 Unix에서 모드 `0644`를 요청해 만듭니다. 프로세스의 umask가 그보다 좁히면 그것을 따르므로, 보통의 umask `022`에서는 `0644`입니다. 다른 사용자로 도는 정적 서버(nginx 등)가 읽을 수 있어야 하기 때문입니다. 0.1.4까지는 원자적 교체에 쓰는 임시 파일(`tempfile`의 `NamedTempFile`)의 기본 모드 `0600`이 이름을 바꾼 뒤에도 남아, 빌드한 사용자만 읽을 수 있었습니다(2026-12-08 점검). 폴더는 전처럼 `create_dir_all`이 umask대로 만듭니다. Windows에는 이 모드가 없습니다. [쓰기와 시험](../crates/serge-web-dev/src/production.rs)

**에셋 참조 치환 (확정, 2026-11-30)**: 프로덕션 빌드는 텍스트 에셋(JS·CSS·매니페스트)과 앱 셸 안의 에셋 참조를 해시 URL로 바꿉니다. `/`나 `./`로 시작하는 경로는 따옴표와 `url()` 안이면 어디서나 바꿉니다. CSS와 매니페스트에서는 꾸밈없는 상대 경로도 같습니다. 스크립트와 HTML에서 꾸밈없는 상대 경로는 URL이 들어가는 자리에서만 바꿉니다. 곧 `src`·`href`·`poster`·`action`·`formaction`·`data-*src` 속성이나 프로퍼티의 `=` 뒤, 그리고 `new URL`·`fetch`·`Worker`·`SharedWorker`·`import()`·`importScripts`·`Audio`·`EventSource`·`serviceWorker.register`·`url()`의 첫 인수입니다. 같은 철자의 다운로드 이름이나 키 같은 문자열은 그대로 둡니다. 다른 자리에서 에셋을 참조하려면 `./`를 붙입니다.

**`SergeBundleManifest` v1**의 필수 필드는 아래와 같습니다. JSON은 camelCase이며 같은 버전에서 알 수 없는 부가 필드는 건너뜁니다. 미지원 버전·모드나 필수 필드 누락은 마운트 오류입니다. 파일명은 URL의 마지막 세그먼트에서 ASCII 영숫자와 `._~-`만 사용하며 `.`·`..`는 거부합니다. JSON 형태 검증 후 아래 마운트 검증을 수행합니다. [기계 판독용 JSON Schema](contracts/serge-bundle-v1.schema.json)

| 필드 | 타입과 의미 |
|---|---|
| `version`, `buildId` | 정수 `1`, 빌드마다 새로 발급한 ULID 문자열. 번들·SSR 핸들러·하이드레이션 부트스트랩이 같은 값을 갖습니다. |
| `assets[]` | 공개할 파일마다 `{url, file, mediaType, bytes, sha256}`. `url`은 `/assets/<sha256>/<이름>`이며 `sha256`은 파일 바이트의 소문자 64자리 16진수, `bytes`는 0 이상의 정수, `file`은 번들 루트 상대 경로입니다. JS/Wasm이 참조하는 URL도 이 목록과 일치해야 합니다. |
| `routes[]` | 라우터 선언 순서의 `{pattern, mode, file?}`. `csr`은 앱 셸 HTML, `ssg`는 빌드 시 열거한 구체 경로별 HTML로 `file`이 필수입니다. `ssr`은 핸들러로 렌더하며 `file`은 허용하지 않습니다. `csr`·`ssr`은 Serge의 전체 세그먼트 `{name}` 패턴을 씁니다. |

생산자와 소비자가 사용하는 Rust 값은 다음 형태입니다. JSON의 `mode` 태그는 `SergeRoute`의 변형을 선택합니다. 파일 길이는 JSON 정수로 정확히 전달할 수 있는 `0..=2^53-1`로 제한합니다. [JSON의 정수 상호운용 범위](https://www.rfc-editor.org/rfc/rfc8259.html#section-6)

```rust
pub struct SergeBundleManifest {
    pub version: u16,
    pub build_id: String,
    pub assets: Vec<SergeAsset>,
    pub routes: Vec<SergeRoute>,
}
pub struct SergeAsset {
    pub url: String,
    pub file: String,
    pub media_type: String,
    pub bytes: u64,
    pub sha256: String,
}
pub enum SergeRoute {
    Csr { pattern: String, file: String },
    Ssg { pattern: String, file: String },
    Ssr { pattern: String },
}
```

예를 들어 `pages/home.html` 하나만 있는 SSG 산출물은 다음과 같습니다.

```json
{
  "version": 1,
  "buildId": "01ARZ3NDEKTSV4RRFFQ69G5FAV",
  "assets": [],
  "routes": [{"pattern": "/", "mode": "ssg", "file": "pages/home.html"}]
}
```

**마운트.** Orbic은 새 번들을 별도 루트에서 전부 검증한 뒤 한 번에 교체합니다. 파일 경로는 정상 상대 경로만 허용하고 심볼릭 링크·상위 경로·공개 에셋과 라우트 HTML의 별칭을 거부합니다. 에셋 길이와 해시(URL·파일·필드 일치), MIME 타입, HTML 존재, 중복 URL·패턴, 에셋·API·관리 접두어를 직접 선언한 UI 라우트의 충돌, SSR 핸들러 존재와 `buildId` 일치를 확인합니다. 실패하면 이전 번들을 계속 제공합니다. 진행 중 응답은 시작한 번들을 끝까지 참조합니다. 새 배포 직전에 열린 페이지가 청크를 받을 수 있도록 현재 및 직전 성공 번들의 검증된 공개 해시 에셋을 제공합니다. 그보다 오래된 페이지에서 에셋이 사라지면 현재 URL을 한 번 다시 로드합니다. 정적 export는 이 직전 번들 에셋 규칙의 예외입니다(§3.6, 제안, 2026-12-08).

**요청.** Orbic의 API·관리 경로가 먼저입니다. 예약 접두어와 그 아래 경로는 해당 어댑터가 끝까지 처리합니다. 예를 들어 미등록 `/v1/...`와 `/assets/...`는 각각 API와 에셋의 404입니다. 나머지 요청은 선언 순서상 처음 일치하는 UI 라우트로 갑니다. 정적 파일은 목록으로만 접근하고, HTML은 라우트 가드를 통과한 뒤에만 제공합니다. 보호된 사용자 데이터를 SSG에 굽지 않습니다. UI 경로의 GET·HEAD를 처리하고, 일치하는 UI 경로의 다른 메서드는 405와 `Allow: GET, HEAD`, 미등록 경로는 404입니다. 요청 경로를 디스크 경로에 이어 붙이지 않습니다. [현재 라우터의 패턴과 탐색 순서](../crates/serge-router/src/lib.rs)

**라우트 권한.** 마운트할 때 앱이 Orbic의 컴포넌트 가드를 UI 경로 그룹에 연결하거나 해당 그룹을 공개로 선언합니다. 호스트는 모든 매니페스트 라우트가 선언된 정책에 속하는지 검사합니다. 번들의 클라이언트 측 리다이렉트는 서버 권한을 부여하지 않습니다. SSR 요청 스코프는 해당 가드를 통과한 인증 주체와 취소 토큰을 상속합니다.

**캐시.** 공개 해시 에셋은 `public, max-age=31536000, immutable`과 SHA-256 ETag를 사용합니다. 이 TTL은 URL이 내용에 묶인 에셋에 정한 제품 기본값입니다. 공개 정적 HTML은 `no-cache`로 재검증하고 보호된 HTML·요청별 SSR은 `private, no-store`로 응답합니다. HEAD·조건부 요청도 먼저 같은 권한을 검사합니다. HEAD는 본문을 전송하지 않습니다. [HTTP 의미론](https://www.rfc-editor.org/rfc/rfc9110.html#section-9.3.2) · [HTTP 캐싱](https://www.rfc-editor.org/rfc/rfc9111.html) · [불변 응답](https://www.rfc-editor.org/rfc/rfc8246.html)

위의 요청·라우트 권한·캐시 규칙은 orbic `SergeHost`가 지킵니다. 정적 export(§3.6, 제안, 2026-12-08)에는 서버의 가드 검사와 요청 때 렌더가 없습니다(§3.6의 "거절하는 라우트"). 캐시 값은 `_headers`에 같게 적고, ETag·조건부 요청·HEAD·405는 그 정적 호스트가 처리합니다.

앱의 `[package.metadata.serge]`에서 `export`에 `SergeApp::run()`을 호출하는 바이너리 이름을, `ssg`에 빌드할 공개 경로 목록을, `ssr`에 서버 렌더링할 라우트 패턴 목록을 지정합니다. 빌더가 앱의 실제 라우터에서 선언 순서와 가드를 읽습니다. 가드가 있는 화면을 SSG로 지정하면 빌드가 실패합니다. 경로 나열과 라우트별 전달 방식은 앱 코드로 옮기고, 이 `ssg`·`ssr` 목록은 덮어쓰기로 남깁니다([§3.2](#route-delivery), 제안, 2026-12-08). 웹 전용 앱이 `export` 실행 파일을 따로 두지 않아도 export되게 하는 것도 같은 계획에 있습니다. 지금은 `export`가 없으면 `/` 하나의 CSR 셸만 나옵니다(`crates/serge-web-dev/src/production.rs:259-267`). 플레이그라운드는 홈을 SSG로 만들고 직접 접근한 `/projects`에는 서버 세션 가드를 적용합니다. 로컬에서 재현하려면 `CHROMEDRIVER=/path/to/chromedriver python3 apps/serge-playground/tests/browser/production.py`를 실행합니다. [프로덕션 빌더](../crates/serge-web-dev/src/production.rs) · [Chrome 통합 테스트](../apps/serge-playground/tests/browser/production.py)

<a id="ssr-v1"></a>

### 3.1 `SergeSsrHandler` v1

다음은 `serge-web-ssr`가 소유하고 `orbic-adapter-serge`가 소비할 네이티브 Rust 시그니처입니다. 헤더를 결정하는 Future와 본문 Stream을 분리합니다.

```rust
use std::{future::Future, pin::Pin};
use bytes::Bytes;
use futures_core::Stream;
use hyve_core::{HyveResult, RequestId, Scope};

pub struct SsrRequest {
    pub path: String,
    pub query: String,
    pub request_id: RequestId,
    pub scope: Scope,
}

pub type SsrBody = Pin<Box<dyn Stream<Item = HyveResult<Bytes>> + Send + 'static>>;
pub enum SsrResponse {
    Html { status: u16, body: SsrBody },
    Redirect { location: String, permanent: bool },
}
pub type SsrFuture = Pin<Box<dyn Future<Output = HyveResult<SsrResponse>> + Send + 'static>>;

pub trait SergeSsrHandler: Send + Sync {
    fn build_id(&self) -> &str;
    fn render(&self, request: SsrRequest) -> SsrFuture;
}
```

Orbic은 매칭한 경로(쿼리 제외), 원본 쿼리(`?` 제외), 요청 ID와 권한 검사 후의 요청 스코프를 넘깁니다. 쿠키·TLS·소켓 타입은 경계 밖에 둡니다. 요청별 Serge 시그널·DOM처럼 `!Send`인 값은 한 실행 스레드에서 생성·사용·해제하고, 소비자가 읽을 때만 진행하는 스트림 또는 유한 용량 채널로 소유한 바이트 청크를 넘깁니다. 연결이 끊기면 Orbic은 요청 스코프를 취소하고 Future·본문을 drop합니다. 생산자도 스코프 취소나 수신자 종료를 관찰해 중단합니다. [Hyve 요청 스코프와 취소](https://github.com/hyperish/hyve/blob/main/crates/hyve-core/src/scope.rs)

`Html`은 200 또는 404와 UTF-8 HTML을, `Redirect`는 같은 출처의 루트 상대 경로와 307(임시)/308(영구)을 뜻합니다. 호스트는 목적지를 URL로 해석해 출처를 확인하고 `//`로 시작하는 값·역슬래시·제어문자를 거부합니다. 헤더를 보내기 전 오류는 Orbic이 요청 ID를 담은 공개 오류로 변환합니다. 전송을 시작한 뒤에는 스트림을 실패로 종료하고 요청 ID를 기록합니다. HEAD는 같은 권한·상태·헤더를 계산한 후 본문 생산을 종료합니다.

Serge는 하이드레이션에 필요한 공개 상태만 `hyve-serde`로 인코딩해 비실행 데이터 블록에 base64로 싣습니다. 부트스트랩은 빌드 ID와 모델/코덱 지문을 확인하고 바이트 검증을 통과한 값만 복원합니다. 오래되거나 손상된 상태는 버리고 같은 URL을 CSR로 새로 마운트합니다. 입력 이벤트나 서버 변경 요청을 자동 재생하지 않습니다. [rkyv 검증](https://rkyv.org/validation.html)

<a id="route-delivery"></a>

### 3.2 라우트 전달 방식과 경로 나열 (제안, 2026-12-08)

§3.2~§3.6은 serge로 hyperish.co를 만드는 데 필요한 웹 출력의 설계입니다. 다음은 사용자가 정했습니다(확정, 2026-12-08).
- "상용 수준 폴리싱"의 첫 합격 기준이 그 사이트입니다.
- 호스팅은 Cloudflare Pages이고, 정본 주소는 apex `hyperish.co`이며 `www`는 apex로 리다이렉트합니다.
- 공개 때 분석은 두지 않습니다.
- 사이트는 영어가 먼저이고, 한국어는 나중에 `/ko/`로 둡니다.

그 밖의 설계는 모두 제안이고, 구현한 부분은 각 절의 "지금 코드"에 적습니다. 단계와 순서는 [`05-implementation-plan.md` §5](05-implementation-plan.md#polish-site)에 있습니다.

**전달 방식.** 라우트마다 브라우저에 무엇을 보낼지 정합니다.

| 방식 | 보내는 것 | 번들 v1의 `mode` |
|---|---|---|
| `static` | 빌드 때 렌더한 HTML만 보냅니다. 모듈 스크립트(wasm)를 넣지 않습니다. | 경로마다 `ssg` |
| `hydrate` | 빌드 때 렌더한 HTML과 모듈 스크립트를 보내고, wasm이 하이드레이션합니다. | 경로마다 `ssg` |
| `csr` | 앱 셸을 보내고, 클라이언트에서만 그립니다. | `csr` |

- 번들 계약(§3의 v1)은 바꾸지 않습니다. `static`과 `hydrate`는 페이지 HTML에 모듈 스크립트가 있는지만 다르므로, 매니페스트는 둘을 구분하지 않고 orbic은 지금처럼 파일을 그대로 서빙합니다.
- `static` 라우트의 컴포넌트와 내용은 wasm에 들어가지 않습니다. 같은 앱 크레이트를 `wasm32`로도 빌드하므로, `static` 라우트는 wasm 빌드의 라우터에 등록하지 않아 그 컴포넌트가 링크되지 않게 합니다. 선언 메서드가 wasm 빌드에서 컴포넌트를 버리는 방법이고(`01-dx-and-dsl.md` "전달 방식과 경로 나열"), CI는 `static` 페이지만 그리는 문구가 `app_bg.wasm`에 없는지 봅니다(아래 "지금 코드"). wasm 크기 예산은 §3.6에 있습니다. 클라이언트 라우터는 `static` 라우트를 그리지 않으므로, 그 경로로 가는 링크는 브라우저 이동입니다([링크 활성화](#link-activation)). 그래서 `static` 페이지를 더해도 wasm 바이트는 같습니다. `static` 페이지 사이를 오가는 것도 모두 브라우저 이동이라, 런타임의 스크롤·제목·포커스 처리가 필요 없습니다.
- 사이트에서는 홈, 제품, 문서, 벤치마크, 404를 `static`으로, `/search`만 `hydrate`로 둡니다.

**경로 나열.** `static`·`hydrate` 라우트의 구체 경로는 앱 코드가 나열합니다.
- 파라미터가 없는 패턴은 그 자체가 경로입니다.
- 파라미터가 있는 공개 라우트(`/docs/{section}/{page}`)는 경로 목록을 내는 함수를 함께 선언해야 합니다. 나열하지 않은 파라미터 라우트를 `static`·`hydrate`로 두면 빌드가 실패합니다.
- 가드가 있는 라우트는 지금처럼 SSG로 낼 수 없습니다(`crates/serge-web-dev/src/production.rs:300-304`).
- `static`·`hydrate` 라우트는 나열한 경로만 `ssg`로 내고, 패턴 자체의 `csr` 폴백은 내지 않습니다. 나열 밖의 경로는 not-found(§3.5)입니다. 지금 빌더는 패턴과 같은 경로가 목록에 없으면 그 패턴을 `csr`(또는 `ssr`)로도 냅니다(`crates/serge-web-dev/src/production.rs:326-338`).
- 경로 목록과 방식은 export 프로토콜 v2(§3.3)로 빌더에 갑니다. 선언 API는 `.static_route`·`.hydrate_route`·`.paths(..)`입니다(제안, 2026-12-14, `01-dx-and-dsl.md` "전달 방식과 경로 나열").
- 파라미터가 있는 `hydrate` 라우트의 나열한 경로(코드의 나열이든 Cargo `ssg` 목록이든)는 클라이언트 라우터도 압니다. 링크 활성화(§1.1)와 not-found(§3.5)가 그 패턴에서는 나열한 경로만 맞는 것으로 보기 때문입니다. 빌더는 그 목록을 패턴별 JSON 객체(`{"/blog/{post}": ["/blog/a"]}`)로 `<script type="application/json" id="serge-listed">` 데이터 블록에 담아 하이드레이션하는 페이지와 앱 셸의 `<head>`에 넣고(`<`는 `\u003c`), wasm은 마운트 전에 그것을 읽습니다(제안, 2026-12-14). 블록이 없는 개발 서버에서는 패턴의 모든 경로가 맞습니다.

**기본값과 Cargo 목록.** 전달 방식을 적지 않은 라우트는 지금처럼 `csr`입니다. §3.1 바로 앞 문단의 Cargo `ssg`·`ssr` 목록은 덮어쓰기로 남습니다.
- `ssg`에 적은 경로는 그 패턴에 대해 코드의 나열을 대신합니다. 방식을 적지 않은 라우트라면 `hydrate`가 됩니다(지금의 `ssg`와 같되, 패턴의 `csr` 폴백은 내지 않음).
- `ssr`은 세 전달 방식과 따로 두는 덮어쓰기입니다. 여기 적은 패턴은 지금처럼 orbic이 요청 때 렌더하고(번들 v1의 `ssr`), 코드에서 정한 방식을 덮습니다. 같은 패턴의 경로를 `ssg`에도 적으면 지금처럼 빌드가 실패합니다(`crates/serge-web-dev/src/production.rs:300-304`). 정적 export는 `ssr` 라우트를 거절합니다(§3.6). 단 코드에서 `static`으로 정한 패턴을 `ssr`에 적으면 빌드가 실패합니다. `static` 라우트는 wasm 라우터에 없어(위 "전달 방식") 하이드레이션할 수 없기 때문입니다.
- 그래서 패턴과 같은 경로만 적은 지금의 앱(플레이그라운드의 `ssg = ["/"]`, `apps/serge-playground/Cargo.toml:67`)은 그대로 빌드되고 결과도 같습니다. 파라미터 패턴의 경로 일부만 적은 앱은 달라집니다. 지금은 나열하지 않은 경로를 그 패턴의 `csr` 폴백이 그리지만, 이 규칙에서는 not-found가 됩니다. 그런 패턴은 경로를 모두 나열하거나 `csr`로 둡니다.

**지금 코드 (2026-12-14)**: 위대로 구현했습니다.
- 라우트는 `serge_router::Delivery`(`Static`·`Hydrate`·`Csr`)와 나열 함수를 가집니다(`crates/serge-router/src/lib.rs`의 `UiFeature::static_route`·`hydrate_route`·`paths`). wasm 빌드에서는 `static_route`·`static_not_found`가 컴포넌트를 버리고 `paths`가 나열 함수를 버립니다.
- 규칙(나열 없는 파라미터 패턴, 가드, `static`+`ssr`, 같은 패턴의 `ssr`+`ssg`, 패턴에 맞지 않거나 앞 라우트가 가로채거나 두 번 나열한 경로, Cargo `ssg`가 `csr` 라우트를 `hydrate`로 바꿈)은 앱 쪽 export가 한곳에서 검사합니다(`crates/serge-web-ssr/src/export.rs`의 `plan`).
- 빌더는 나열한 경로마다 번들 v1의 `ssg` 라우트를 쓰고, 패턴의 `csr` 폴백은 내지 않습니다. `static` 페이지에서는 모듈 스크립트를 모두 빼고 `data-serge-prerendered` 표시도 두지 않으며, `hydrate` 페이지는 지금처럼 모듈 스크립트와 그 표시를 둡니다(`crates/serge-web-dev/src/production.rs`의 `routes`, `pages.rs`). `serge-listed` 블록도 `pages.rs`가 쓰고, wasm은 `serge_web_dom::run`에서 읽습니다(`crates/serge-web-dom/src/lib.rs`의 `apply_listed_paths`).
- wasm을 싣지 않는 `static` 페이지도 다른 페이지처럼 셸 head의 `serge.css` 링크를 받습니다(§1.1 "지금 코드"). 그래서 스크립트 없이 같은 모습이고 OS의 라이트·다크를 따릅니다. 글은 앱 자신의 serge가 export v2 결과의 `stylesheet`로 줍니다(§3.3). M1이 2026-12-14에 잠시 둔 `<style id="serge-style">` 복사본(라이트 테마 하나)은 M2와 합치며 이 링크로 바꿨습니다.
- 사이트 fixture(`apps/serge-site`)가 이 모양이고, `apps/serge-cli/tests/site.rs`는 그 빌드에서 `static` 페이지에 모듈 스크립트가 없고 `static` 문서만 그리는 문구가 `app_bg.wasm`에 없는지(`hydrate` 페이지의 문구는 있는지) 봅니다.
- 41dea66까지는 SSG 경로가 Cargo 목록뿐이었고, 나열한 패턴도 CSR로 함께 나갔으며, 모든 SSG 페이지가 모듈 스크립트를 실었습니다.

<a id="export-v2"></a>

### 3.3 export 프로토콜 v2 (제안, 2026-12-08)

빌더(`hyve-serge build`)가 앱의 내보내기 실행 파일을 돌려 라우트 목록과 페이지 HTML을 얻는 약속입니다. 번들 v1(§3)과는 다른 계약입니다.

**v1 (지금 코드, 41dea66).** 빌더는 `SERGE_EXPORT_OUTPUT`에 결과 파일 경로를 주고 실행 파일을 돌립니다(`crates/serge-web-dev/src/production.rs:222-244`).
- `SERGE_EXPORT_PATH`가 없으면 앱은 `[패턴, 보호 여부]` 쌍의 JSON 배열을 씁니다(`crates/serge/src/lib.rs:274-278`).
- 있으면 그 경로의 `#serge-root` 안쪽 HTML을 렌더해 씁니다(같은 파일 270-272). M2부터 렌더는 테마를 받지 않습니다.
- 빌더는 SSG 경로마다 프로세스를 하나씩 띄웁니다(`production.rs:305`). 결과에는 버전, head, 상태 코드가 없습니다.

**v2.** 빌더는 v2를 요청하는 표시, Cargo 덮어쓰기 목록(§3.2), `site.origin`(§3.4)을 넘겨 프로세스를 한 번만 띄웁니다. 앱은 그 프로세스 안에서 라우트 목록과 모든 경로의 렌더 결과를 씁니다.
- **라우트 목록**: 패턴마다 가드 여부, 전달 방식, 나열한 경로.
- **경로마다**:
  - 경로와 상태 코드(보통 200, not-found 라우트는 404, §3.5).
  - head(§3.4). `serge-web-ssr`가 이스케이프까지 마친 태그입니다.
  - canonical 절대 URL과 noindex 여부. 정적 export는 `sitemap.xml`을 쓸 때 태그를 다시 읽지 않고 이 값을 씁니다(§3.6).
  - `#serge-root` 안쪽 HTML. 렌더는 테마를 받지 않습니다([스타일 모델](#style-model)).
  - 이 경로로 301 리다이렉트할 옛 경로 목록. 문서 front matter의 `redirect_from`에서 오고, 정적 export의 `_redirects`가 됩니다(§3.6).
- **스타일시트**: 앱 팔레트의 `serge.css`입니다(§1.1). 빌더가 자기 serge로 만들지 않는 것은, 미리 빌드한 `hyve-serge`가 다른 serge에 고정된 앱을 빌드하면 kind 규칙이 그 앱의 위젯과 어긋나기 때문입니다. v1에는 이 자리가 없어, v1로 답하는 이전 serge의 앱은 wasm이 주입합니다.
- **에셋 채널**: export하면서 만든 파일(생성한 이미지·데이터 등)을 번들에 싣는 길입니다.
  - 앱은 빌더가 준 폴더에 파일을 쓰고, 이름과 미디어 타입을 결과에 적습니다.
  - URL은 내용으로 정해지는 `/assets/<sha256>/<이름>`이므로, 앱이 같은 렌더 안에서 그 URL을 페이지에 적을 수 있습니다.
  - 빌더는 해시를 다시 계산해 맞는지 확인한 뒤 매니페스트 `assets[]`에 넣습니다(번들 v1 형식 그대로).
- **형식**: UTF-8 JSON이고, 최상위 객체의 `version`이 `2`입니다. 타입은 양쪽이 이미 의존하는 `serge-web-ssr`에 한 번만 정의합니다.
- **v1도 계속 읽습니다.** v1 앱은 v2 표시를 모르고 JSON 배열을 쓰므로, 빌더는 그것을 보고 v1 방식(경로마다 프로세스, head·상태 없음)으로 돌아갑니다. 미리 빌드해 배포한 새 `hyve-serge`가 이전 serge에 고정된 앱도 빌드해야 하기 때문입니다.

**지금 코드 (2026-12-14)**: v2를 구현했고, 빌더는 v1도 읽습니다.
- 타입과 상수는 `crates/serge-web-ssr/src/export.rs`에 있습니다. 요청(`ExportRequest`: `version`, `ssg`, `ssr`, `origin`, `assetsDir`, `trailingSlash`)은 파일로 쓰고 그 경로를 `SERGE_EXPORT_REQUEST`로, 결과 파일 경로는 v1처럼 `SERGE_EXPORT_OUTPUT`으로 줍니다. 결과(`ExportResult`)는 `version`, `routes`(패턴, 가드, 전달 방식, `ssr` 여부, 경로), `notFound`(not-found 화면의 전달 방식), `pages`, `assets`, `stylesheet`입니다. 페이지마다 경로(not-found는 없음), 상태, 제목, head, canonical, noindex, HTML, `redirectFrom`이 있습니다. head와 `redirectFrom`은 head API(§3.4)가 들어올 때까지 비어 있고, 제목은 `SergeApp::title`입니다. `stylesheet`는 앱 팔레트의 `serge.css`이고, 팔레트가 대비 검사(`01-dx-and-dsl.md` "앱 팔레트")를 지나지 못하면 앱이 모자란 짝을 적고 export를 실패시킵니다(`crates/serge/src/export.rs`의 `checked_stylesheet`). 빌더는 그 글을 `/assets/<sha256>/serge.css`로 쓰고 셸의 head에 링크합니다(`crates/serge-web-dev/src/production.rs`의 `stylesheet_asset`).
- 앱 쪽은 `crates/serge/src/export.rs`입니다. 요청이 있으면 v2로, 없으면 v1(경로 목록, 또는 `SERGE_EXPORT_PATH` 한 경로의 HTML)로 답합니다. 에셋 채널은 `serge::export_asset`이고, 앱은 요청의 폴더에 `<sha256>-<이름>`으로 씁니다.
- 실행 파일 없이 라이브러리로 export하는 길이 하나 더 있습니다(`01-dx-and-dsl.md` "웹 전용 앱의 export"). `serge::exporter!`가 C 심볼 `serge_export_v2`를 정의하고, 빌더는 `cargo build -p <앱> --lib`로 만든 호스트용 라이브러리를 `hyve-serge __serge-export <라이브러리> <요청> <결과>` 자식 프로세스에서 불러(libloading) 그 심볼을 부릅니다. 앱의 패닉이나 `process::exit`가 빌더를 끝내지 않게 하려고 프로세스를 따로 둡니다. 심볼이 없으면 종료 코드 3이고, 빌더는 그 앱을 export하지 않은 앱으로 봅니다(`crates/serge-web-dev/src/exporter.rs`). 라이브러리는 export가 필요하거나(아래) 패키지 폴더의 Rust 파일(`target`과 `.`으로 시작하는 폴더는 빼고)에 `exporter!`라는 글자가 있을 때만 빌드합니다(제안, 2026-12-14). 그 밖의 웹 앱(serge 0.1.4 템플릿으로 만든 웹 전용 앱 등)은 라이브러리를 호스트용으로, 어쩌면 네이티브 스택까지 컴파일하지 않고 지금처럼 셸만 냅니다. 다른 크레이트의 매크로로 감싸 부르는 등 그 글자가 패키지에 없으면 `site`·`ssg`·`ssr`가 없는 앱의 코드 선언(`static_route` 등)은 export되지 않고 셸만 나가므로, 그런 앱은 `exporter!`를 직접 부릅니다.
- export가 필요한데(`ssg`·`ssr` 목록이나 `site`가 있음) 둘 다 없으면 빌드가 실패하고 `serge::exporter!`를 알려 줍니다. 필요하지 않으면 지금처럼 `/`에 앱 셸만 냅니다.
- 결과가 JSON 배열이면 v1입니다. 빌더는 41dea66의 방식(경로마다 프로세스)으로 돌아가고, 결과는 그때와 같습니다. 다른 `version`은 거절합니다. 시험: `crates/serge/tests/export.rs`(새 앱의 v2와 v1 응답), `crates/serge-web-dev/src/exporter.rs`·`production.rs`의 시험(v1만 아는 앱을 흉내 낸 스크립트).

<a id="page-head"></a>

### 3.4 페이지별 head (제안, 2026-12-08)

페이지마다 `<head>`에 들어갈 항목을 렌더하면서 모읍니다.
- **항목**: `<title>`, description, canonical, Open Graph(`og:*`), `twitter:card`, JSON-LD, 아이콘 링크, `theme-color`, noindex(`<meta name="robots" content="noindex">`).
- **canonical**: 사이트 출처와 경로를 이은 절대 URL이고, `og:url`도 같은 값입니다.
  - 출처는 `[package.metadata.serge] site = { origin = "https://hyperish.co" }`에서 읽습니다. hyperish.co는 apex가 정본입니다(확정, 2026-12-08).
  - 경로는 쿼리를 빼고 끝 슬래시 없이 씁니다. §3.6의 끝 슬래시 변형에서만 붙입니다.
- **겹칠 때**: 같은 항목이 여럿이면 마지막 값을 씁니다. 레이아웃이 기본값을 두고 페이지가 덮어쓰는 순서입니다. `og:*`는 property마다 하나만 남깁니다.
- **이스케이프**: JSON-LD는 실행되지 않는 데이터 블록(`<script type="application/ld+json">`)으로 내고, 직렬화한 JSON의 `<`를 모두 `\u003c`(JSON의 유니코드 이스케이프)로 바꿉니다. JSON에서 `<`는 문자열 안에만 나오므로 값은 그대로이고, 내용에 `</script`·`<!--`·`<script`가 남지 않습니다. `</`만 `<\/`로 바꾸면 `<!--<script>`를 담은 값 때문에 뒤의 `</script>`가 블록을 닫지 못하고 페이지의 나머지가 블록에 들어갑니다([HTML 표준의 script 내용 제약](https://html.spec.whatwg.org/multipage/scripting.html#restrictions-for-contents-of-script-elements)). 그 밖의 값은 `escape_html`로 이스케이프합니다(`crates/serge-web-ssr/src/render.rs:10`).
- **누가 넣는지**:
  - 모으기와 직렬화는 `serge-web-ssr`이 맡습니다. export는 v2 결과로 넘기고(§3.3), SSR 핸들러(§3.1)는 자기 HTML 안에 같은 head를 냅니다.
  - 빌더는 셸의 `<title>`을 바꾸고 나머지 태그를 `</head>` 앞에 넣습니다.
  - 기본 셸의 빈 아이콘(`<link rel="icon" href="data:,">`)은 빼고, 아이콘은 이 API가 맡습니다. 페이지와 레이아웃이 아이콘을 정하지 않고 앱의 `public/`에 `favicon.ico`도 없으면 빌더가 지금처럼 `<link rel="icon" href="data:,">`를 넣어, 브라우저의 `/favicon.ico` 요청과 404를 막습니다(`05-implementation-plan.md` 프리릴리스 기록의 alpha.0).
- **스트리밍**: 스트리밍 SSR(§1.1의 3번)이 들어오면 head는 첫 본문 청크 전에 끝나야 합니다. 지금 SSR은 동기 렌더라(`crates/serge-web-ssr/src/render.rs:25-32`) 이 문제가 없습니다.
- **클라이언트의 제목**: 하이드레이션하는 라우트(`hydrate`, Cargo `ssr` 목록의 패턴)에서는 클라이언트의 `document.title`도 이 API가 정합니다.
  - 마운트와 클라이언트 이동 때 페이지가 정한 제목을 쓰고, 페이지가 정하지 않았을 때만 `SergeApp::title`을 씁니다. 그래서 하이드레이션 전후의 `<title>`이 같습니다.
  - 이번 단계에서 클라이언트가 바꾸는 것은 제목뿐이고, 다른 태그는 서버 HTML의 것을 그대로 둡니다.
  - CI는 export한 각 `hydrate` 페이지에서 하이드레이션 전과 뒤의 `#serge-root`와 `<title>`이 같은지 봅니다.
- **언어**: 영어가 먼저이므로(확정, 2026-12-08) 셸의 `lang="en"`을 그대로 씁니다. 페이지별 `lang`은 `/ko/`를 더할 때 이 API에 더합니다.
- **앱 쪽 API**: `ui!`의 `Head { .. }` 노드입니다(`01-dx-and-dsl.md` §1의 "콘텐츠 위젯과 head"). 모으는 방식의 레퍼런스는 `leptos_meta`입니다(`02-architecture.md` §3 끝).

**지금 코드 (2026-12-14)**: 위대로 구현했습니다.
- `Head`는 `serge-core`의 빌더이고(`crates/serge-core/src/head.rs`), 타깃마다 설치하는 `HeadSink`에 자기가 정한 항목을 넘긴 뒤 본문에는 아무것도 그리지 않습니다. 렌더러(`render.rs`)는 바뀌지 않았습니다.
- 모으기·합치기·직렬화는 `crates/serge-web-ssr/src/head.rs`입니다. `render_page`가 렌더하며 `Head`를 트리 순서로 모으고, `PageHead::merge`가 항목마다 마지막 값을 고르며(`icons`는 목록째, `redirect_from`은 모두), `PageHead::tags`가 이스케이프한 태그를 냅니다. JSON-LD는 JSON인지 확인하고, 아니면 그 페이지의 export가 실패합니다.
- export v2(§3.3)가 페이지마다 제목, 태그, canonical, noindex, 아이콘 여부, `redirectFrom`을 넘깁니다. 제목은 페이지의 `Head`, 없으면 `SergeApp::title`입니다. not-found 페이지는 noindex 태그를 갖고 canonical이 없습니다(`crates/serge/src/export.rs`).
- 빌더는 셸의 `<title>`을 바꾸고 나머지 태그를 `</head>` 앞에 넣습니다. 아이콘을 링크한 페이지와, `public/favicon.ico`가 있는 앱의 모든 페이지와 셸에서는 빈 아이콘을 뺍니다(`crates/serge-web-dev/src/pages.rs`, `production.rs`).
- 브라우저에서는 `serge_web_dom::run`이 `document.title`을 `Head`에 맡깁니다(`crates/serge-web-dom/src/lib.rs`의 `HeadTitle`). 마운트할 때 `app.title`로 먼저 덮지 않으므로, 하이드레이션하는 페이지는 빌드가 준 제목을 그대로 가집니다.
- 시험: `crates/serge-core/src/head.rs`·`crates/serge-web-ssr/src/head.rs`의 단위 시험, `crates/serge/tests/export.rs`, `crates/serge/tests/web.rs`의 `the_document_title_follows_the_mounted_heads`(카드 안에 둔 `Head`, 레이아웃의 기본값, 이동과 시그널), `apps/serge-cli/tests/site.rs`의 `every_page_gets_its_title_and_head`. 하이드레이션 전후의 `#serge-root`와 `<title>`을 브라우저에서 비교하는 시험은 정적 export(§3.6)의 브라우저 시험과 함께 둡니다.
- 41dea66에는 페이지별 head가 없었습니다. 셸의 `<title>`은 패키지 이름이었고, wasm이 실행되면 `document.title`을 `SergeApp::title`(기본 `"serge"`)로 덮었습니다.

<a id="public-files"></a>

### 3.5 `public/` 루트 파일과 not-found (제안, 2026-12-08)

**`public/`.** 앱 패키지의 `public/`(`web/` 옆) 아래 파일은 해시하지 않고, 같은 상대 경로로 출력의 루트에 그대로 싣습니다.
- 주소가 고정이어야 하는 파일(`robots.txt`, `favicon.ico`, `.well-known/*`, OG 이미지)을 위한 것입니다.
- 개발 서버도 같은 주소로 서빙해, dev와 정적 export가 같게 합니다. orbic이 서빙하는 번들은 아래처럼 아직 다릅니다.
- 내용을 고쳐 쓰지 않습니다(위 에셋 참조 치환의 대상이 아님).
- 라우트 HTML, `/assets/`, 정적 export의 생성 파일(§3.6)과 주소가 겹치면 빌드가 실패합니다. 단 `robots.txt`는 앱이 두면 그것을 쓰고 생성하지 않습니다.
- 번들 v1 매니페스트에는 이 파일들의 목록이 없으므로 orbic은 아직 서빙하지 않습니다. v1은 모르는 부가 필드를 건너뛰므로 선택 필드로 목록을 더할 수는 있지만, 이번 단계에서는 정하지 않습니다.

**not-found 라우트.** 앱은 맞는 라우트가 없을 때 그릴 not-found 라우트를 하나 둘 수 있습니다.
- 서버 렌더와 export는 그것을 상태 404로 렌더하고, 정적 export는 루트의 `404.html`로 씁니다. 이 페이지는 noindex이고 sitemap에 들어가지 않습니다.
- 클라이언트 라우터도 not-found 라우트를 압니다. 페이지를 불러오거나 기록을 오갈 때 주소에 맞는 라우트가 없으면(파라미터가 있는 `hydrate` 패턴은 나열한 경로에 없으면, §3.2) 그것을 그립니다. 그래서 `hydrate`로 낸 404 페이지나 앱 셸이 하이드레이션 뒤에도 같은 내용을 보입니다. 단 클라이언트가 그리는 것은 not-found 라우트가 `static`이 아닐 때뿐입니다. `static`이면 wasm에 없으므로(§3.2), 맞지 않는 주소는 브라우저가 불러 서버의 404 페이지(정적 export에서는 `404.html`)를 받습니다.
- 링크나 `navigate`로 가는, 클라이언트가 그리지 않는 경로는 not-found로 그리지 않고 브라우저 이동을 합니다([링크 활성화](#link-activation)). 서버에 그 경로의 정적 페이지가 있을 수 있기 때문입니다.
- not-found 라우트도 전달 방식(§3.2)을 가지며, 사이트에서는 `static`입니다.
- orbic이 맞는 라우트가 없을 때 이 페이지를 404 본문으로 쓰는 것은 orbic 쪽 후속입니다.

**지금 코드 (2026-12-14)**:
- `public/`은 위대로입니다. 개발 빌드는 `web/`을 복사한 뒤 `public/`을 같은 상대 경로로 번들 폴더에 써서 개발 서버가 그 주소로 서빙하고, 프로덕션 빌드는 해시하지 않은 바이트를 번들 루트에 `0644`로 씁니다(`crates/serge-web-dev/src/public.rs`, `bundle.rs`, `production.rs`). `index.html`·`404.html`·`serge-bundle.json`·`sitemap.xml`·`_headers`·`_redirects`, `assets/`·`pages/` 아래, 라우트 HTML(`/about`의 `about.html`과 `about/index.html`), 그리고 `web/`의 파일이나 `wasm-bindgen`이 쓰는 `app.js`·`app_bg.wasm`과 주소가 겹치면 개발 빌드와 프로덕션 빌드가 모두 그 파일을 적고 실패합니다. 심볼릭 링크도 거부합니다. 41dea66에서는 프로덕션 빌드가 `web/`의 `.html`을 버리고 나머지를 해시된 `/assets/<sha256>/<이름>`으로만 실었고(원래 주소의 사본은 디버그 빌드에만), 개발 서버에서 되던 고정 주소가 release에 없었습니다.
- not-found 라우트는 `SergeApp::not_found(..)`이고(`01-dx-and-dsl.md` 앱 루트), 클라이언트 라우터가 맞는 라우트가 없는 주소에 그것을 그립니다. 없으면 serge의 "Page not found"를 그립니다(`crates/serge-router/src/lib.rs`, 41dea66에서는 `No screen for {path}`). `static`이 아닐 때만 클라이언트가 그린다는 조건과 상태 404의 렌더(export v2, `404.html`)는 §3.2·§3.3·§3.6과 함께 구현합니다.
- 시험: 번들 루트와 개발 서버의 `/.well-known/security.txt`(`apps/serge-cli/tests/site.rs`, 사이트 fixture `apps/serge-site`), 겹치는 주소와 심볼릭 링크(`public.rs`의 단위 시험), 네이티브와 헤드리스 Chrome의 not-found 화면(`crates/serge/tests/app.rs`, `web.rs`).
- orbic `SergeHost`는 맞는 라우트가 없으면 HTML 페이지 없이 `route_not_found` 오류를 냅니다(orbic 693e6b1, `crates/orbic-adapter-serge/src/lib.rs:336-338`).

<a id="static-export"></a>

### 3.6 정적 export 어댑터 (제안, 2026-12-08)

검증된 번들을, 매니페스트를 읽지 않는 일반 정적 호스트가 서빙할 수 있는 파일 폴더로 바꿔 씁니다. `serge-web-dev`의 출력이고, 서빙은 그 호스트가 합니다(`02-architecture.md` §2). 첫 호스트는 Cloudflare Pages이고(확정, 2026-12-08), `_headers`·`_redirects`는 Pages가 읽는 형식입니다. 외부 호환은 어댑터로 한다는 패밀리 규칙(`hyperish/docs` `00-vision.md`)에 따라 번들 계약은 바꾸지 않습니다.

**입력과 출력 폴더.**
- 같은 빌드에서 번들을 검증한 뒤 돕니다.
- 입력은 검증된 번들(`VerifiedBundle`), export v2 결과(경로별 head·상태·canonical·noindex·리다이렉트, §3.3), 앱의 `public/`(§3.5), `site.origin`(§3.4)입니다.
- export v1만 말하는 앱에는 정적 export를 내지 않고 그 이유(head·상태·리다이렉트가 없음)를 알립니다. 번들은 지금처럼 냅니다.
- 번들 폴더에는 이전 빌드의 `pages/<buildId>/`가 남으므로(빌더가 지우지 않음), 출력은 빈 폴더에 새로 씁니다. 폴더의 자리는 `target/serge-site/<패키지>`이고, `hyve-serge build --site-out <폴더>`로 바꿉니다(제안, 2026-12-14). 번들의 자리(`target/serge/<패키지>`, `--out`)와 따로입니다.
- 앱의 `[package.metadata.serge]`에 `site`가 있으면 `hyve build`가 번들과 함께 이 폴더를 내고, `wrangler pages deploy <dir>` 한 줄을 알립니다(`hyve/docs/01-dx-and-dsl.md`의 "정적 사이트").

**파일.**

| 파일 | 내용 |
|---|---|
| 라우트 HTML | `static`·`hydrate` 경로마다 하나입니다. 기본은 `<path>.html`(`/docs/x` → `docs/x.html`, `/` → `index.html`)이고 canonical에 끝 슬래시가 없습니다. 끝 슬래시 변형은 `<path>/index.html`이고, canonical과 sitemap 주소에 끝 슬래시를 붙입니다. 가드도 파라미터도 없는 `csr` 라우트는 앱 셸을 그 경로의 파일로 씁니다(나머지는 아래 "거절하는 라우트"). |
| `assets/<sha256>/<이름>` | 번들의 해시 에셋을 그대로 복사합니다. |
| `404.html` | not-found 라우트(§3.5)입니다. 앱에 not-found 라우트가 없어도 serge의 최소 404 페이지를 늘 씁니다. Pages 문서에 따르면 최상위 `404.html`이 없을 때 모르는 경로에 루트 `index.html`을 줍니다(M1 fixture로 확인할 것). |
| `public/`의 파일 | 그대로 루트에 둡니다(§3.5). |
| `sitemap.xml` | noindex가 아닌 `static`·`hydrate` 페이지의 canonical 절대 URL입니다. |
| `robots.txt` | 모두 허용하고 `Sitemap: <origin>/sitemap.xml`을 적습니다. 앱이 `public/robots.txt`를 두면 그것을 씁니다. |
| `_redirects` | `redirect_from`(§3.3)의 옛 경로마다 새 경로로 301입니다. |
| `_headers` | 아래 캐시·CSP·noindex 규칙입니다. |

**`_headers`.**
- **캐시**:
  - `/assets/*`는 `Cache-Control: public, max-age=31536000, immutable`로 §3의 캐시와 같습니다.
  - HTML과 `/pagefind/*`(검색 색인)는 매번 다시 확인하게 합니다(`no-cache`).
- **CSP**: 모든 경로에 붙입니다.
  - CSP는 `serge-web-ssr`의 상수 하나(`CONTENT_SECURITY_POLICY`)로 두고, orbic `SergeHost`도 그 상수를 씁니다. 2026-12-14에 serge에 상수를 두었고, orbic은 아직 같은 값을 자기 상수로 씁니다(orbic 693e6b1, `crates/orbic-adapter-serge/src/lib.rs:28`). orbic이 serge의 상수를 쓰도록 바꾸는 것은 orbic 쪽 일입니다.
  - 공개 때 분석을 두지 않으므로(확정, 2026-12-08) 외부 출처를 허용하지 않습니다. 나중에 분석을 더하면 CSP 허용과 개인정보 안내를 함께 바꿉니다.
  - 덮어쓴 속성의 inline 스타일이 남으므로 `style-src`의 `'unsafe-inline'`은 그대로입니다. style 속성 없는 엄격한 CSP는 이번 단계에 넣지 않습니다.
  - Cloudflare zone이 HTML을 고치는 기능(Rocket Loader, 이메일 난독화, 자동 분석 비컨)은 꺼 둡니다. 켜 두면 이 CSP에 없는 스크립트가 들어갑니다.
- **pages.dev noindex**: `*.pages.dev` 호스트에는 `X-Robots-Tag: noindex`를 붙여 검색에 잡히지 않게 합니다. 이 호스트에는 미리보기 배포(`<hash>.<project>.pages.dev`, 브랜치 별칭)뿐 아니라 프로덕션 배포의 `<project>.pages.dev`도 있습니다. Pages 문서가 noindex를 기본으로 붙인다고 적는 것은 미리보기 배포뿐이므로, `_headers`에 Pages 문서의 절대 URL 규칙 둘(`https://:project.pages.dev/*`, `https://:version.:project.pages.dev/*`)을 두고 각각 `X-Robots-Tag: noindex`를 붙입니다(2026-12-08, [Pages `_headers` 문서](https://developers.cloudflare.com/pages/configuration/headers/)). M1 fixture에서는 `<project>.pages.dev`와 미리보기 호스트의 응답 헤더를 기록하고, apex에 noindex가 붙지 않는지는 M5에서 DNS를 연결한 뒤 확인합니다.

**링크 검사 (제안, 2026-12-25).** 폴더를 쓰기 전에 모든 HTML 파일(`404.html` 포함)의 `href`와 `src`를 봅니다. 하나라도 어긋나면 파일과 주소를 모두 알리고 export가 실패합니다.
- 사이트 안의 주소(`/docs`, `../x`, `site.origin`으로 시작하는 절대 URL)는 폴더의 파일로 풀려야 합니다. 정적 호스트처럼 `/docs`는 `docs.html`이나 `docs/index.html`입니다. `sitemap.xml` 같은 만들어진 파일도 됩니다.
- `_redirects`의 옛 경로를 가리키면 실패하고 새 주소를 알려 줍니다. 사이트가 자기 옛 주소를 쓸 이유가 없습니다.
- `#앵커`는 그 페이지에 같은 `id`의 요소가 있어야 합니다.
- 바깥 주소의 `href`는 `site = { origin = "..", link_hosts = ["github.com", "docs.rs"] }`에 적은 호스트만 됩니다. `link_hosts`를 적지 않으면 바깥 링크는 보지 않습니다. 하위 도메인은 따로 적습니다. 그 주소가 살아 있는지는 확인하지 않습니다(네트워크가 필요한 일이라 빌드에 넣지 않음).
- 바깥 주소의 `src`는 `link_hosts`와 상관없이 실패합니다. CSP가 막는 것을 배포 전에 알기 위해서입니다. `data:`는 됩니다. 파일을 불러오는 `<link>`(`stylesheet`, `icon`, `preload` 등)의 `href`도 `src`로 봅니다.
- `mailto:`, `tel:`은 그대로 둡니다. 그 밖의 스킴은 실패합니다. `<script>`와 `<style>`의 내용은 보지 않습니다. 브라우저가 그리는 `csr` 화면의 링크는 HTML에 없으므로 보지 못합니다.

**검색 (제안, 2026-12-25).** `site = { origin = "..", search = true }`이면 새 폴더에 Pagefind 1.6.0을 실행해 `/pagefind/`에 색인을 둔 뒤 폴더를 바꿔 넣습니다. 색인이 실패하면 이전 폴더가 남습니다.
- 색인하는 것은 `web::data_pagefind_body: ""`를 단 위젯의 내용뿐입니다. 표시한 페이지가 하나도 없으면 실패합니다. 표시는 문서에만 두고 레이아웃에는 두지 않습니다. 그래야 내비게이션, `/search`, 404가 결과에 나오지 않습니다.
- Pagefind는 `PATH`, `HYVE_TOOLS/pagefind-1.6.0/bin` 순으로 찾고, 버전이 정확히 같아야 합니다. `HYVE_TOOLS_INSTALL=1`이면 `wasm-bindgen`처럼 설치합니다. 없으면 `cargo install pagefind --version =1.6.0 --locked`를 알려 주고 실패합니다. 검색을 켠 사이트를 색인 없이 내면 `/search`가 조용히 깨지기 때문입니다.
- 라우트와 `public/`의 파일은 `/pagefind` 아래에 둘 수 없습니다.
- 검색 화면은 `hydrate` 라우트이고 `import("/pagefind/pagefind.js")`로 색인을 부릅니다. 색인은 검색할 때 받으므로 문서 페이지의 무게는 그대로입니다. 개발 서버에는 색인이 없습니다. 검색 화면은 그 사실을 보입니다.
- JavaScript가 없으면 검색 화면은 입력을 감추고 사이트맵 링크를 보입니다(`serge-no-script`, `01-dx-and-dsl.md` §1).

<a id="dev-pages"></a>

**개발 서버의 페이지 (제안, 2026-12-25).** 클라이언트는 `static` 라우트를 그리지 않으므로(§3.2), wasm만 만드는 개발 빌드로는 그 페이지를 볼 수 없습니다. 그래서 개발 빌드도 프로덕션 빌드와 같은 exporter(§3.3)를 돌리고, 개발 서버가 그 HTML을 냅니다. 문서를 저장할 때마다 그 페이지를 보기 위한 것이고, 위의 폴더는 만들지 않습니다.
- **export하는 앱**: `static` 라우트가 있는 앱입니다. `site`가 있거나, 패키지 폴더의 Rust 파일에 `static_route`나 `static_not_found`라는 글자가 있으면 그렇게 봅니다(파일을 읽는 범위는 §3.3의 `exporter!`와 같음). 라우트를 다른 크레이트에 선언한 앱은 `site`가 있어야 합니다.
  - 나머지 앱의 개발 빌드는 그대로 wasm만 만듭니다. 템플릿과 플레이그라운드의 `export`는 창을 띄우는 실행 파일이라, 그 앱까지 export하면 브라우저가 이미 그리는 페이지를 위해 네이티브 스택을 컴파일합니다.
  - `static` 라우트가 있는데 exporter가 없으면, 그 페이지가 보이지 않는다는 것과 넣을 줄(`serge::exporter!(app);`)을 알리고 wasm만으로 띄웁니다.
- **빌드**: 호스트용 라이브러리는 wasm과 한 번의 `cargo build`로 만듭니다(`--target wasm32-unknown-unknown --target <호스트>`). Cargo는 같은 빌드 폴더를 쓰는 두 빌드를 나란히 돌리지 않으므로, 따로 부르면 저장할 때마다 기다리는 시간이 두 빌드의 합이 됩니다. `desktop = false`가 아닌 앱은 라이브러리를 따로 빌드해 창의 빌드와 의존성을 나눠 쓰고, `export` 실행 파일도 따로 빌드합니다.
- **답하는 것**: 끝 슬래시와 쿼리는 보지 않고 다음 순서로 찾습니다. 모든 HTML에 다시 불러오기 스크립트를 넣습니다.

  | 주소 | 답 |
  |---|---|
  | `static` 경로 | export한 문서. 모듈 스크립트가 없고 `serge.css`를 링크합니다. |
  | `hydrate` 경로 | export한 문서와 모듈 스크립트 |
  | 번들의 파일(`web/`, `public/`, 해시 에셋) | 그 파일 |
  | `csr`·`ssr` 라우트에 맞는 주소 | 앱 셸. 브라우저가 그립니다. |
  | 그 밖의 주소 | not-found 페이지(§3.5), 상태 404. `/x.png`처럼 확장자가 있으면 글 한 줄의 404 |

  API 접두어(§2.1)는 이보다 먼저 백엔드로 갑니다. export하지 않는 앱에서는 지금처럼 확장자가 없는 모든 주소가 앱 셸입니다.
- **실패**: 프로그램과 페이지는 한 빌드로 함께 바뀝니다. Cargo든 export(나열 규칙, 팔레트의 대비, JSON-LD)든 하나라도 실패하면 오류를 터미널에 알리고 마지막으로 성공한 빌드를 그대로 서빙합니다. 첫 빌드가 실패하면 지금처럼 끝납니다.
- **프로덕션과 다른 것**:
  - 개발 빌드에는 빌드 ID가 없으므로 `hydrate` 페이지는 서버의 노드를 이어받지 않습니다. wasm이 지우고 다시 그립니다. 재빌드 뒤 되살린 `dev_signal`의 값(`01-dx-and-dsl.md` §2)이 export한 HTML의 값과 다를 수 있기 때문입니다.
  - 링크 검사, 검색 색인, `sitemap.xml`, `_redirects`, `_headers`(CSP 포함)는 `hyve build`에만 있습니다.
- **지금 코드 (2026-12-25, 공개 전)**: 위 규칙대로입니다. 개발 빌드는 `crates/serge-web-dev/src/dev.rs`의 `build_dev`, 주소마다 답하는 것은 `server.rs`의 `handle`입니다. export 결과로 문서를 만드는 코드는 프로덕션 빌드와 같은 함수입니다(`pages.rs`의 `documents`).
  - **걸리는 시간**: `apps/serge-site`를 Apple M5 Pro에서 이 기능의 앞과 뒤를 번갈아 돌려 쟀습니다(`hyve-serge dev --web`, 디버그 빌드, 저장은 가운데값).

    | | 앞 | 뒤 |
    |---|---|---|
    | 빈 빌드 폴더에서 첫 페이지까지 | 10.5초 | 12.8초 |
    | `.md` 저장부터 다시 불러오기까지 | 1.20초 | 1.50초 |
    | `.rs` 저장부터 다시 불러오기까지 | 0.81초 | 1.12초 |

    저장에 더해진 0.3초의 대부분은 macOS가 처음 보는 라이브러리를 불러오기 전에 검사하는 시간입니다(같은 라이브러리를 다시 불러 export하면 0.02초 아래). 시스템 로그에는 그동안 `syspolicyd`가 Apple 서버에 공증 기록을 묻는 요청이 있었고, 그것이 0.2초였습니다. 그러니 이 시간은 네트워크에 따라 달라집니다. 다른 운영체제에서는 재지 않았습니다. 기다림을 줄이려고 exporter를 `wasm-bindgen`과 나란히 돌립니다. 저장부터의 시간에는 바뀐 파일을 알아채는 시간(0.15~0.55초)이 들어 있습니다. export하지 않는 앱(플레이그라운드)은 앞뒤가 같았습니다(첫 페이지 10.6초, 저장 0.90초).
  - **오류는 한 번**: `build.rs`는 타깃마다 돌아 문서의 오류가 두 번 나옵니다. `hyve-serge`의 출력이 터미널이 아니면(`hyve dev`가 띄운 때) 같은 실패를 한 번만 내보냅니다. `hyve-serge dev`를 터미널에서 직접 부르면 Cargo의 진행 표시를 그대로 두므로 두 번 보입니다. 컴파일러의 오류는 Cargo가 한 번만 냅니다.
  - 시험: `dev.rs`의 단위 시험(주소마다의 답, export하는 앱), `apps/serge-cli/tests/site.rs`의 `the_dev_server_shows_the_exported_pages`, CI의 `apps/serge-cli/tests/dev_pages.py`(Chrome에서 `static` 페이지의 스타일과 wasm이 없음, 저장, 문서의 오류와 export의 오류 뒤에 남는 마지막 빌드, `/search`, 404).

**wasm 크기 예산 (제안, 2026-12-25).** 사이트의 wasm은 `hydrate` 라우트에서만 받고, 문서를 더해도 바이트가 같습니다. 예산은 release `app_bg.wasm`을 brotli(품질 11)로 압축한 크기에 두고, `apps/serge-site`를 CI에서 재어 넘으면 실패합니다. 값은 **130,000바이트**입니다. 2026-12-25에 `apps/serge-site`(검색 화면 하나)를 재니 원본 568,960바이트, brotli 11로 약 114,000바이트였고, 그 14% 위로 잡았습니다.

**URL과 호스트 동작.**
- serge 패턴은 끝 슬래시를 금지하므로(`crates/serge-web-ssr/src/manifest.rs:198`), 기본은 끝 슬래시 없는 canonical과 `<path>.html`입니다. 라우터는 빈 마디를 버리므로 `/docs`와 `/docs/`가 같은 라우트에 맞습니다(`crates/serge-router/src/lib.rs:407`).
- `/docs`와 `/docs/{section}/{page}`처럼 `docs.html`과 `docs/` 폴더가 함께 생길 때 Pages가 어떻게 답하는지는 확인한 적이 없습니다.
  - M1 첫머리에 이런 충돌을 담은 fixture를 올려, `/docs`, `/docs/`, `/docs.html`, `/docs/a`, `/docs/a/`, `/nope`의 상태 코드와 `Location`을 기록합니다.
  - 문제가 있으면 끝 슬래시 변형으로 바꿉니다.
- URL 경로는 ASCII만 씁니다. 라우터가 고정 마디를 퍼센트 디코딩하지 않고 비교하기 때문입니다(`crates/serge-router/src/lib.rs:414`). 한글은 제목 앵커 id에만 씁니다.
- `www`를 apex로 리다이렉트하는 것은 사용자가 정했습니다(확정, 2026-12-08). 그 리다이렉트는 이 폴더가 아니라 호스트 설정으로 만듭니다.

**거절하는 라우트.** 정적 호스트는 요청 때 렌더하거나 권한을 확인할 수 없습니다.
- 파라미터가 있는 `csr` 라우트가 있으면 export가 실패합니다. 셸을 둘 파일 경로가 없기 때문입니다.
- 가드가 있는 라우트가 있으면 `csr`이어도 export가 실패합니다. 정적 호스트는 HTML을 내기 전에 권한을 확인할 수 없기 때문입니다(orbic `SergeHost`는 가드를 통과한 뒤에만 HTML을 냄, §3 "요청").
- 보호된 라우트와 SSR 라우트를 SSG로 내지 않는 기존 검사(`crates/serge-web-dev/src/production.rs:300-304`)는 그대로 씁니다.
- `ssr` 라우트가 있어도 export가 실패합니다. 요청 때 렌더할 서버가 없어 쓸 파일이 없기 때문입니다.

**이전 배포의 에셋.** 정적 호스트는 배포마다 폴더 전체를 바꾸므로, 직전 번들의 에셋을 남기지 않습니다. 그래서 §3 마운트의 "현재 및 직전 성공 번들의 공개 해시 에셋 제공"은 정적 export에 적용하지 않습니다. 이 예외를 받아들이는 이유는 다음과 같습니다.
- `static` 페이지는 wasm을 받지 않습니다. 다만 배포 직전에 열린 페이지가 나중에 불러오는 이미지(`Image`의 기본 `loading: Loading::Lazy`)는 내용이 바뀌어 해시 URL이 달라졌으면 받지 못합니다. 새로 고치면 회복됩니다.
- 배포 직전에 열린 `hydrate` 페이지가 사라진 에셋을 받지 못하면, SSG HTML은 그대로 보이되 wasm이 바뀌었으면 상호작용이 없고, 내용이 바뀐 lazy 이미지는 `static` 페이지처럼 받지 못합니다. 새로 고치면 회복됩니다.

**지금 코드 (2026-12-14)**: 위 표대로 구현했습니다(`crates/serge-web-dev/src/static_site.rs`). `site`가 있는 앱의 `hyve-serge build`가 번들을 검증하고 설치한 뒤 이 폴더를 쓰고, 폴더와 `wrangler pages deploy <폴더>` 줄을 알립니다. `hyve build` 아래에서는(`HYVE_STAGE_REPORT`가 있으면) 그 줄 대신 `site\t<패키지>\t<폴더>`를 보고 파일에 적고, hyve가 모든 일을 마친 뒤 그 줄을 보입니다(hyve `docs/01-dx-and-dsl.md` "정적 사이트"의 "단계 보고", 제안).
- 끝 슬래시 변형은 `site = { origin = "..", trailing_slash = true }`로 고릅니다(제안, 2026-12-14). 기본은 `false`이고, 고르면 파일·canonical·sitemap·`_redirects`의 대상이 함께 바뀝니다. 위 #5 fixture의 결과로 정합니다(`04-open-questions.md` #5).
- 라우트 HTML의 경로는 마디마다 ASCII 영숫자와 `-._~`만 쓰고, 마지막 마디에 확장자를 둘 수 없습니다(그런 파일은 `public/`에 둠). 어기면 export가 실패합니다.
- `404.html`은 not-found 화면을 `static`으로 정했으면 모듈 스크립트 없이, 아니면(`csr`·`hydrate`, 앱이 정하지 않았으면 serge의 화면을 `static`으로) 하이드레이션하는 페이지로 씁니다. 클라이언트도 모르는 주소에 같은 화면을 그리기 때문입니다. noindex 태그를 갖고 canonical은 없습니다.
- `_redirects`의 옛 경로는 `/`로 시작하는 평범한 경로여야 하고(`*`·`:` 없음), 사이트의 페이지 주소와 겹치면 export가 실패합니다. Pages는 파일이 있어도 리다이렉트를 먼저 따르므로 그 페이지가 가려지기 때문입니다. 같은 옛 경로를 두 페이지가 쓰거나 2,000줄을 넘어도 실패합니다.
- `_headers`는 `/*`에 `Cache-Control: no-cache`와 CSP를, 그 뒤의 `/assets/*`에 `! Cache-Control`과 immutable을 둡니다. Pages는 같은 헤더를 정한 규칙이 여럿이면 값을 쉼표로 잇고, `! 이름`은 앞의 규칙이 붙인 헤더를 뗍니다(2026-12-14, Pages `_headers` 문서). 그리고 `*.pages.dev`의 두 절대 URL 규칙에 `X-Robots-Tag: noindex`를 둡니다. 첫 줄의 주석은 이 도구가 쓴 폴더라는 표시이고, 비어 있지 않은 폴더는 그 표시가 있을 때만 바꿔 씁니다. 새 폴더는 옆에 만든 뒤 바꿔 넣어, 실패한 export가 이전 폴더를 남깁니다. 파일은 `0644`, 폴더는 `0755`입니다.
- export v1 앱(이전 serge)에는 이유를 알리고 번들만 냅니다.
- 시험: `static_site.rs`의 단위 시험, `apps/serge-cli/tests/site.rs`의 `the_build_writes_a_static_site_folder`, 그리고 CI의 `apps/serge-site/tests/static_site.py`. 마지막 것은 폴더를 Pages 문서대로 답하는 로컬 서버(`_redirects`, `_headers`의 순서와 `!`, `/x.html`·`/x/index.html`의 리다이렉트, `404.html`)로 띄우고 Chrome에서 봅니다. `static` 페이지에 모듈 스크립트가 없고 그 사이의 링크가 문서 이동인지, `hydrate` 페이지가 하이드레이션 전의 노드·`#serge-root` 텍스트·`<title>`을 그대로 둔 채 입력에 답하는지, 404, 그리고 CSP 위반을 포함한 콘솔 오류가 없는지입니다. 실제 Pages의 답은 #5 fixture가 확인합니다.
- 41dea66에는 이 어댑터가 없었습니다. SSG 페이지는 `pages/<buildId>/<n>.html`로만 나오고 URL 대응은 `serge-bundle.json`에만 있어, 여러 페이지 사이트를 orbic `SergeHost` 없이 서빙할 수 없었습니다.
- §3 마운트의 "에셋이 사라지면 한 번 다시 로드"는 클라이언트에 아직 없습니다. 셸의 부트스트랩(`crates/serge-web-dev/src/bundle.rs:39-42`)에 실패 처리가 없고, `serge-web-dom`에도 그런 코드가 없습니다.

**링크 검사·검색·예산의 지금 코드 (2026-12-25, 공개 전).** 위 규칙대로입니다. 링크 검사는 `crates/serge-web-dev/src/links.rs`, 색인은 `static_site.rs`의 `index`, Pagefind를 찾는 일은 `tools.rs`의 `Tools::pagefind`입니다.
- 검색 화면은 앱의 코드입니다(`apps/serge-site/src/search.rs`). `inline_js`의 짧은 스크립트가 색인을 부르고, 결과의 발췌는 HTML로 넣지 않고 글로 읽어 위젯으로 그립니다. 위 CSP에서 Pagefind의 워커와 wasm이 돕니다(Chrome 159에서 확인).
- 문서가 세 쪽인 이 사이트에서 첫 검색이 받는 것은 압축 전 153,306바이트입니다(`pagefind.js` 47KB, 워커 43KB, 영어 wasm 60KB, 나머지가 색인과 발췌). 글자를 치기 전에는 아무것도 받지 않습니다.
- Pagefind 1.6.0은 이웃한 `<th>`의 글을 붙여 읽어, 표의 제목 줄이 발췌에 `KeyNeededWhat it says`처럼 나옵니다. 본문 칸은 떼어 읽습니다.
- **문서를 더해도 wasm이 같은지**: 같은 소스에 문서 한 쪽을 더해 견주었습니다. 빌드 ID가 없는 빌드에서 `wasm-bindgen`이 낸 `app_bg.wasm`은 바이트까지 같습니다. 프로덕션 번들의 wasm은 빌드마다 새로 만드는 빌드 ID(16바이트)를 담으므로 소스가 같아도 빌드마다 다릅니다. 그래서 문서만 고친 배포도 `/search`의 wasm URL을 바꿉니다.
- 시험: `links.rs`의 단위 시험, `apps/serge-cli/tests/site.rs`(색인한 쪽의 수, 표시, 문서의 글이 wasm에 없음), CI의 `static_site.py`(입력, 결과, 없는 낱말, 결과 링크, CSP 위반), `static_theme.py`(JS를 끈 `/search`), `wasm_budget.py`. CI의 두 작업이 `cargo install pagefind --version 1.6.0 --locked`를 합니다.

<a id="webview-v1"></a>

## 4. 옵트인 웹뷰 동기화 v1 (Phase 3 설계 확정, 2026-11-26)

Android는 Cargo의 `[package.metadata.android] webview = true`와 `serge/webview`를 켜고 NativeActivity의 물리 픽셀 영역에 `webview::Slot::attach`로 시스템 WebView를 붙입니다. 슬롯별 HTTPS 출처에서 해시가 검증된 문서와 자산을 제공하고 AndroidX WebKit 1.12.1로 최상위 문서의 메시지만 받습니다. 마지막 핸들이 해제되면 해당 뷰와 메시지 수신을 종료합니다. [Android 슬롯](../crates/serge-adapter-webview/src/android.rs) · [AndroidX WebViewCompat](https://developer.android.com/reference/androidx/webkit/WebViewCompat)

`serge-adapter-webview`를 선택한 앱에서 호스트는 슬롯의 상태와 이벤트 결과를 소유합니다. 웹뷰는 검증된 로컬 번들의 최상위 문서 하나를 마운트합니다. 외부 탐색·새 창·하위 프레임·외부 스크립트는 브리지에서 차단합니다. 문서 전환 시작 시 이전 브리지를 폐기하며 슬롯과 문서 출처를 네이티브에서 확인합니다. 이 격리를 보장할 수 없는 플랫폼에서는 브리지를 열지 않습니다. Wry는 플랫폼에 따라 iframe의 요청 URL 대신 메인 프레임 URL을 전달하므로 URL 검사 하나에 의존할 수 없습니다. [Wry IPC 핸들러의 플랫폼별 제약](https://docs.rs/wry/0.58.0/wry/struct.WebViewBuilder.html#method.with_ipc_handler)

**버전과 레일 협상.** `Hello`와 `Ready`는 먼저 UTF-8 JSON 객체로 교환합니다. 공통 키는 `version`, `kind`, `buildId`, `session`, `generation`, `fingerprint`입니다. 지문은 16자리 소문자 16진수입니다. 호스트의 로컬 번들과 빌드 ID가 다르면 그 번들을 다시 마운트합니다. 프로토콜 v1을 양쪽이 이해하면, `Ready.rail`은 지문이 같을 때 `rkyv`, 다를 때 `json`입니다. 서로 지원하는 프로토콜 버전이 없으면 입력을 중지하고 버전을 표시합니다. [공통 레일 호환 규칙](https://github.com/hyperish/docs/blob/main/docs/02-core-contracts.md)

**프레임.** 고속 레일은 표준 base64로 인코딩한 바이너리 프레임 하나를 문자열 IPC로 보냅니다. 앞 4바이트는 ASCII `SGWV`, 다음은 `version: u16 LE = 1`과 봉투 지문 `u64 LE`입니다. 네이티브와 웹의 Wasm이 버전·지문을 확인한 뒤 `hyve-serde`의 정렬·`bytecheck` 검증을 거쳐 본문을 읽습니다. 표준 레일은 같은 메시지를 `hyve-serde` JSON 객체로 보내며 `kind`는 소문자로 시작하는 camelCase 이름, 봉투의 세대·순번은 정규 10진 문자열입니다. 이 표현을 핸드셰이크에서도 씁니다. 잘못된 아카이브나 JSON은 실행하지 않습니다. 재협상에도 세션·순번·이벤트 ID를 유지합니다. 초기 상한은 바이너리 프레임 또는 JSON UTF-8 본문 64 KiB이며, base64 길이도 할당 전에 제한합니다. 큰 데이터는 권한과 수명이 묶인 별도 참조로 전달합니다. [Hyve 코덱](https://github.com/hyperish/hyve/blob/main/crates/hyve-serde/src/lib.rs) · [rkyv 검증](https://rkyv.org/validation.html)

**주소와 순서.** 모든 본문에는 `session`(인증 주체와 슬롯에 묶인 호스트 발급 ULID), `generation: u64`(문서를 열 때마다 증가), `kind`가 있습니다. `session`은 식별자입니다. 호스트는 이벤트마다 현재 권한도 검사합니다. 상태 순번과 이벤트 순번은 세션 안에서 방향별로 독립적이며 `u64` 1부터 시작합니다. 0은 수신 이력 없음입니다. 이벤트 `id`는 생성 시 발급한 ULID입니다. 같은 요청을 다시 보낼 때 유지합니다. 순번과 큰 정수는 JS `Number`를 거치지 않습니다.

핸드셰이크 후 데이터 종류는 `Snapshot(stateSeq, state, lastEvent)`, `AckState(stateSeq)`, `Event(eventSeq, id, payload)`, `EventResult(eventSeq, id, outcome)`, `Resync(lastStateSeq)` 순서로 바이너리 태그 0~4를 사용합니다. `lastEvent`는 없거나 `(eventSeq, id, outcome)`이며 `outcome`은 진행 중, 성공 값, 공개 오류 중 하나입니다. 두 끝은 같은 어댑터의 봉투 타입을 사용하며 지문에 앱의 상태·이벤트·결과 모델과 코덱 버전을 포함합니다.

| 메시지 | 수신자가 할 일 |
|---|---|
| 호스트 → `Hello`, 문서 → `Ready` | 새 세대와 빌드 ID를 교환합니다. 로컬 번들의 빌드 ID와 새 세대가 일치하고 레일 협상이 끝나야 프레임을 받습니다. 호스트는 보관한 마지막 이벤트 순번·ID·결과(또는 진행 중)와 현재 상태 전체를 보냅니다. |
| 호스트 → `Snapshot(stateSeq, state, lastEvent)`, 문서 → `AckState(stateSeq)` | 최초·재동기화 스냅샷은 그 순번을 기준점으로 세웁니다. 정상 전달은 직전 +1이며 적용한 뒤 ACK합니다. 중복은 다시 ACK하고, 간격이 벌어지면 `Resync`로 현재 전체 스냅샷을 요청합니다. 미확인 스냅샷은 하나만 두고 그 사이의 상태 변경은 다음 스냅샷으로 합칩니다. 상태 관찰에서 개별 편집 이벤트를 추론하지 않습니다. |
| 문서 → `Event(eventSeq, id, payload)`, 호스트 → `EventResult(eventSeq, id, result)` | 문서는 같은 출처의 탭 세션 저장소에 비밀이 없는 미확인 이벤트 하나를 기록한 뒤 보냅니다. 호스트는 예상 순번만 수락하고, 실행 전에 ID·내용을 진행 중으로 기록합니다. 같은 순번·ID·내용의 재전송에는 진행 상태 또는 보관한 결과를 회신합니다. 동일 ID에 다른 내용, 건너뛴 순번은 실행하지 않고 재동기화합니다. 권한 거부를 포함한 최종 결과까지 순번을 소비합니다. |
| 리로드·종료 | 문서는 `Ready` 후 전체 상태를 적용한 다음 보관한 이벤트를 대조합니다. 이미 완료면 결과만 반영하고, 미수신이면 **원래 순번·ID**를 새 세대에 다시 보냅니다. 진행 중이면 결과를 기다립니다. 호스트는 다음 이벤트를 수락할 때까지 직전 결과를 유지합니다. 이전 세대의 프레임·ACK는 무시합니다. |

이벤트 처리 중에는 입력 제출을 일시 중지하고 `busy`를 표시합니다. 상태 갱신과 달리 이벤트는 덮어쓰지 않습니다. 호스트 재시작·주체 변경·순번 소진은 새 세션을 요구합니다. 이전 세션의 대기 이벤트는 자동 전송하지 않으며, 결과가 불명인 외부 쓰기는 앱의 영속 멱등 키와 상태 조회로 조정합니다. 재전송 가능한 이벤트는 원문을 안전하게 보관할 수 있는 작업으로 제한합니다. 자격 증명이나 민감한 입력은 저장하지 않고 호스트가 소유한 단발 작업으로 처리합니다. [공통 취소·부수효과 계약](https://github.com/hyperish/docs/blob/main/docs/02-core-contracts.md)

ACK·결과가 유실되면 같은 세대에서 같은 순번·내용으로 재전송합니다. v1의 기본 응답 대기는 1초이고 최대 세 번 재전송한 뒤 입력을 멈추고 새 세대로 핸드셰이크합니다. 재접속에도 실패하면 연결 끊김을 표시하고 대기 이벤트를 유지합니다. 이는 로컬 브리지의 유실 감지와 재시도 횟수에 정한 기본값입니다. 진행 중 응답은 실행을 다시 시작하지 않으며, 호스트가 완료 결과를 현재 세대로 전달합니다.


호스트는 `VerifiedBundle`과 HTML 해시로 `LocalDocument::from_bundle`을 호출하고, `WindowHandle::with_native` 안에서 `Slot::attach`에 현재 상태·권한 함수·이벤트 핸들러를 전달합니다. 로컬 문서의 `sergeWebview.connect({buildId, onState, onResult, onStatus})`가 첫 스냅샷을 받으면 `sergeWebview.submit(payload)`로 작업을 제출할 수 있습니다. 핸들러는 `slot.update(state)`와 `slot.finish(event, result)`로 결과를 보냅니다. WASM 문서는 `codec: {encode, decode}`와 모델 지문을 함께 넘깁니다. Linux의 X11 창에는 WebKitGTK 4.1과 GTK 3이 필요합니다. [실행 중인 호스트 예제](../apps/serge-playground/tests/webview.rs) · [문서 스크립트](../apps/serge-playground/tests/browser/webview.js)

### 모바일 위젯 전달

`package.metadata.serge.widgets`에 선언 파일 경로를 배열로 두고 Android용 `android_package`를 설정합니다. `hyve build`가 정적 선언을 검사하고, `--format apk,aab`는 Gradle로 실제 앱의 리소스·NativeActivity와 생성된 Android 라이브러리를 병합합니다. 위젯이 있는 앱의 Gradle 실행 파일은 `HYVE_GRADLE`로 지정할 수 있습니다. 반환된 `PlatformWidget`의 `kind`와 `state_json`을 `AndroidSystem::update_widget`에 넘기면 지정한 Glance 인스턴스나 해당 종류 전체를 갱신합니다. 진행 알림은 `ongoing_notification`과 `cancel_notification`으로 게시·교체·취소합니다. [정적 선언](../apps/serge-playground/src/platform_widgets.rs) · [Android 위젯](https://developer.android.com/develop/ui/compose/glance/configuration) · [알림 API](https://developer.android.com/reference/android/app/Notification.Builder)

생성한 iOS 앱에서 `--format ios-sim` 또는 `ipa`는 WidgetKit 확장을 빌드하고 호스트 서명 전에 앱의 `PlugIns`에 포함합니다. 홈 위젯은 `ios::publish_widget`로 App Group의 모델을 원자적으로 교체하고 타임라인을 갱신합니다. Shortcuts의 읽기 동작은 이 상태를 반환합니다. Live Activity는 `ios::start_activity`가 돌려준 ID로 `update_activity`와 `end_activity`를 호출합니다. 홈 위젯의 App Group 기본 식별자는 `group.<앱 번들 ID>`이며, `[package.metadata.ios] widget_app_group`에서 지정할 수 있습니다. 기기 서명 시 앱과 확장 모두 그 그룹 권한이 필요합니다. [WidgetKit 타임라인](https://developer.apple.com/documentation/widgetkit/timelineprovider) · [App Intent 인증 정책](https://developer.apple.com/documentation/appintents/intentauthenticationpolicy/requiresauthentication)

### 모바일 기기 입력과 창

Android API 30 이상에서는 시스템 표시줄, 화면 컷아웃, 화면 키보드가 차지하는 영역을 `WindowInsets`에서 읽어 네이티브 콘텐츠 좌표로 변환합니다. 같은 영역이 렌더링, 터치, 접근성에 적용됩니다. Pixel 6 인수 테스트는 상단의 카운터 링크를 터치한 뒤 프로젝트 저장과 재조회를 검사합니다. [Android 창 처리](../crates/serge-platform-desktop/src/android_access.rs) · [터치 인수 테스트](../apps/serge-playground/tests/android/projects.py)

Android 앱의 `AndroidSystem::window_posture`는 Jetpack에서 받은 창 기준 접힘 영역, 차폐 및 분리 상태를 제공합니다. 일반 화면은 빈 목록을 반환합니다. `SensorKind::HingeAngle`은 센서가 있는 기기에서 각도를 도 단위로 제공합니다. `AndroidSystem::enter_picture_in_picture`는 매니페스트에 PiP 지원을 선언한 Activity를 UI 스레드에서 전환합니다. [플레이그라운드 매니페스트](../apps/serge-playground/android/AndroidManifest.xml) · [에뮬레이터 인수](../apps/serge-playground/tests/android/sdk.py)

Android `hw::CameraTexture`는 호출자의 EGL 컨텍스트에서 Camera2의 외부 OES 텍스처, 타임스탬프와 UV 변환을 제공합니다. Vulkan 1.1에서는 `hw::CameraBufferReader`가 받은 이미지의 AHardwareBuffer를 `hw::vulkan_camera::VulkanCameraImage`로 가져옵니다. 장치에서 외부 버퍼·외부 큐 패밀리·YCbCr 변환을 켜고 acquire와 release를 기록한 뒤 마지막 GPU 사용이 끝날 때까지 이미지를 유지합니다. Apple `MetalCamera`는 Core Video 버퍼를 wgpu 텍스처로 가져오며, GPU가 사용을 마칠 때까지 IOSurface를 유지합니다. Apple 마이크는 앱의 `NSMicrophoneUsageDescription`과 OS 승인을 확인합니다. iOS 앱은 입력을 허용하는 오디오 세션을 설정한 뒤 `hw::Microphone::open`으로 단일 채널 PCM 링을 엽니다. [Metal 카메라](../crates/serge-native-gpu/src/camera.rs) · [AVAudioEngine 입력 노드](https://developer.apple.com/documentation/avfaudio/avaudioengine/inputnode) · [Android 기기 입력](../crates/serge-native-sys/src/android/)

iOS는 `IosSystem::for_window`로 창을 지정하거나 활성 창이 하나일 때 `foreground`로 선택합니다. 이 핸들은 UIKit의 Alert·Action Sheet, 공유 시트, 클립보드, 햅틱과 Application Support 경로를 제공합니다. 백그라운드 실행 핸들을 해제하거나 OS가 만료를 알리면 해당 작업을 종료합니다. Android는 매니페스트의 VIEW 필터로 받은 URI를 `launch_uri`로 읽고 `vibrate_waveform`으로 진동과 일시 정지를 조합합니다. Android 앱은 Cargo의 `[package.metadata.android]`에서 `background_task = true`를 켜고 앱이 보일 때 `AndroidSystem::background_task`를 호출합니다. 동시에 진행하는 작업은 화면에 표시하는 알림을 공유하며, 첫 요청으로부터 최대 165초 안에 끝납니다. Android가 서비스를 중단하거나 마지막 핸들이 해제되면 연장도 끝납니다. [UIKit](../crates/serge-native-sys/src/ios.rs) · [Android](../crates/serge-native-sys/src/android.rs) · [Android 단기 서비스](https://developer.android.com/develop/background-work/services/fgs/service-types#short-service)

데스크톱의 `system::set_task_progress(window, desktop_entry, percent)`는 0~100의 진행률을 표시하고 `None`으로 해제합니다. macOS는 앱 Dock 타일의 배지를, Windows는 해당 창의 작업표시줄 버튼을 갱신합니다. Linux에서는 설치된 `.desktop` 파일명을 넘기면 지원 런처가 세션 D-Bus 신호를 받습니다. [플랫폼 구현](../crates/serge-platform-desktop/src/system/progress.rs) · [AppKit 인수](../apps/serge-playground/tests/system_menu.rs) · [D-Bus 인수](../apps/serge-playground/tests/system_x11.rs)

Android와 iOS에서 `stylus_pad(StylusArea)`로 창 콘텐츠 안의 물리 픽셀 영역을 지정합니다. 핸들이 있는 동안 이 영역의 터치는 그리기 표면이 받습니다. `drain()`은 펜·지우개의 접촉 ID, 위치, 필압(0~1), 기울기(화면 법선 기준 라디안), 시각과 단계를 반환합니다. OS가 묶어 보낸 이동 샘플을 순서대로 읽고, 512개 버퍼에서 밀려난 샘플 수를 함께 반환합니다. Android 시스템 입력 디스패처로 펜 떼기·지우개 취소를 검증했습니다. [Android 입력](../crates/serge-native-sys/android/StylusPad.java) · [UIKit 입력](../crates/serge-native-sys/src/ios/stylus.rs) · [Android 펜 축](https://developer.android.com/develop/ui/views/touch-and-input/stylus-input/advanced-stylus-features) · [Apple Pencil 입력](https://developer.apple.com/documentation/uikit/handling-input-from-apple-pencil)

Android 앱은 Cargo의 `package.metadata.android.document_picker = true`로 시스템 파일 선택을 포함합니다. `pick_document`와 `create_document`가 반환한 content URI를 `read_document`나 `write_document`로 열면 앱은 공급자의 파일 디스크립터를 소유합니다. Android DocumentsUI에서 생성·내용 쓰기·다시 선택해 읽기·취소를 검증합니다. iOS의 `IosSystem::pick_document`는 지정된 UTI의 샌드박스 복사본을 가져오고 `export_document`는 기존 파일의 복사본을 내보냅니다. [Android 인수](../apps/serge-playground/tests/android/sdk.py) · [iOS 파일 피커](../crates/serge-native-sys/src/ios/documents.rs)

각 창의 `WindowSpec::placement(WindowPlacement { floating, bounds_file })`와 동적으로 여는 `WindowHandle::open_placed`는 항상 위 표시와 위치 복원을 지원합니다. 복원할 창마다 별도 파일을 지정합니다. 일반 상태의 논리 크기와 모니터상의 물리 위치, 최대화 여부를 기록하며 이전 모니터가 없으면 현재 화면에서 엽니다. [창 배치](../crates/serge-platform-desktop/src/placement.rs) · [프로세스 재시작 인수](../apps/serge-playground/tests/window_placement.rs)

`NotificationCategory`에 등록한 명령은 요청 ID와 명령 ID로 전달됩니다. Android 앱은 `package.metadata.android.notifications = true`를 켜고 알림 권한을 얻은 뒤 `post_local_notification`으로 게시합니다. `take_notification_action`은 시스템이 전달한 명령 하나를 앱 전용 저장소에서 꺼냅니다. Apple 앱은 시작할 때 `AppleNotifications::install`에 전체 카테고리와 콜백을 전달하고 반환된 핸들을 유지합니다. APNs 페이로드와 로컬 알림에서 같은 카테고리를 쓸 수 있습니다. [Android 구현](../crates/serge-native-sys/src/android/notifications.rs) · [Apple 구현](../crates/serge-native-sys/src/apple_notifications.rs) · [시스템 알림창 인수](../apps/serge-playground/tests/android/sdk.py)

iOS의 `IosSystem::pick_date`와 `pick_time`은 지정한 창에 UIKit 선택기를 표시합니다. 선택 결과는 현지 날짜 `YYYY-MM-DD` 또는 24시간제 `HH:MM`입니다. 취소하거나 시트를 내려 닫은 경우를 분리하며 핸들을 해제하면 시트도 닫힙니다. [UIKit 날짜·시간](../crates/serge-native-sys/src/ios/date_time.rs)

지문 인수 테스트는 API 35 테스트 에뮬레이터에 가상 지문 하나를 등록한 뒤 `SERGE_ANDROID_FINGERPRINT`에 그 번호(1~10)를 지정해 실행합니다. 시스템에서 다른 지문이 거부된 것을 확인한 다음 등록된 지문으로 인증하고 새 요청을 뒤로 가기로 닫습니다. [SDK 인수](../apps/serge-playground/tests/android/sdk.py) · [에뮬레이터 지문 입력](https://developer.android.com/studio/run/emulator-console#finger)

macOS에서 `MenuBarPopover::new`에 제목과 앱의 `NSViewController`, 포인트 단위 크기를 전달하고 `DesktopSystem::menu_bar_popover`에 보관하면 상태 버튼으로 팝오버를 열고 닫습니다. Windows의 메뉴 단축키는 해당 창의 Win32 가속기 표로 전달됩니다. Linux X11은 창 안에 GTK 메뉴 막대를 배치하고 해당 높이만큼 앱의 콘텐츠 영역을 조정합니다. Wayland 세션에서 XWayland를 사용할 수 있으면 시스템 UI를 요청한 앱과 `webview` 피처를 켠 앱은 GTK 자식 창에 같은 X11 디스플레이를 사용합니다. `GDK_BACKEND=wayland`는 Wayland 창을 명시적으로 선택합니다. 일반 창과 D-Bus 트레이는 순수 Wayland에서도 동작합니다. GTK 3 인수에서 모든 메뉴 명령이 전달됐고, 창을 닫을 때 `muda`의 단축키 해제 경고가 한 번 기록됐습니다. Linux 파일 선택은 시스템의 XDG 데스크톱 포털을 사용하고 포털이 없는 환경에서는 Zenity가 대신 엽니다. [AppKit 팝오버](../crates/serge-platform-desktop/src/system/popover.rs) · [GTK 메뉴](../crates/serge-platform-desktop/src/system/x11.rs) · [X11 인수](../apps/serge-playground/tests/system_x11.rs) · [Wayland 데스크톱 인수](../apps/serge-playground/tests/linux/wayland.py)

Apple의 `hw::AppleHaptics::open`은 기기의 진동 지원 여부를 확인합니다. `vibrate_waveform`은 Android와 같은 `HapticPulse` 배열을 받습니다. 각 구간의 밀리초 길이와 0~255 세기를 Core Haptics 패턴으로 옮기며 세기 0은 쉼입니다. macOS 프레임워크가 세 구간의 패턴을 읽어 실제 재생 길이 0.4초를 반환하는지 확인했습니다. [Apple 진동 패턴](../crates/serge-native-sys/src/apple_haptics.rs) · [Apple 패턴 형식](https://developer.apple.com/documentation/corehaptics/representing-haptic-patterns-in-ahap-files)

iOS의 `IosDeepLinks`는 앱이 선언한 스킴에 해당하는 URL을 메인 스레드의 라우트 콜백으로 전달합니다. 생성된 winit 앱에서는 시작할 때 `install_application()`으로 등록합니다. 자체 앱 또는 장면 델리게이트를 둔 호스트는 UIKit이 넘긴 URL을 `forward_url`로 전달합니다. 사용자 지정 스킴은 앱의 `CFBundleURLTypes`에 등록합니다. 시스템으로 URL을 보내는 `IosSystem::open_url`은 UIKit의 수락 여부를 돌려줍니다. iOS 웹뷰 인수 앱은 영역 크기를 변경한 뒤 두 레일의 상태 복원·권한 거부를 검사하고 `simctl openurl`로 들어온 프로젝트 URL을 대조합니다. [UIKit 링크](../crates/serge-native-sys/src/ios/links.rs) · [시뮬레이터 인수](../apps/serge-playground/tests/ios/webview.py)
