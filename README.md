# SEO Blog Generator

네이버 상위 노출 블로그 글을 자동으로 생성하는 데스크톱 앱입니다.
키워드를 입력하면 경쟁 페이지를 분석하고, Google Gemini AI를 활용해 SEO에 최적화된 블로그 콘텐츠를 생성합니다.

## 주요 기능

- **경쟁 페이지 자동 분석** - 네이버 블로그 검색 결과 상위 페이지를 크롤링하여 제목 패턴, 헤딩 구조, 핵심 키워드를 분석합니다.
- **SEO 최적화 콘텐츠 생성** - 분석 결과를 바탕으로 경쟁 페이지보다 우수한 블로그 글을 자동 생성합니다.
- **홍보 콘텐츠 자연 삽입** - 홍보할 서비스/제품 정보를 입력하면 정보성 글 안에 자연스럽게 녹여냅니다.
- **이미지 삽입 위치 추천** - 본문에 적합한 이미지 위치와 AI 이미지 생성 프롬프트를 추천합니다.
- **피드백 학습** - 생성된 콘텐츠에 피드백을 남기면 이후 생성 시 반영합니다.
- **실시간 스트리밍** - 콘텐츠 생성 과정을 실시간으로 확인할 수 있습니다.
- **생성 이력 관리** - 이전에 생성한 콘텐츠를 저장하고 관리합니다.

## 기술 스택

| 구분 | 기술 |
|------|------|
| 프레임워크 | [Tauri v2](https://tauri.app/) |
| 백엔드 | Rust |
| 프론트엔드 | HTML / CSS / JavaScript (바닐라) |
| AI 모델 | Google Gemini API (2.5 Flash / Flash Lite / Pro) |
| 데이터베이스 | SQLite (rusqlite) |
| 검색 엔진 | 네이버 블로그 검색 |

## 사전 요구사항

- [Rust](https://www.rust-lang.org/tools/install) (1.70 이상)
- [Tauri CLI v2](https://tauri.app/start/)
  ```bash
  cargo install tauri-cli --version "^2"
  ```
- **Google Gemini API 키** - [Google AI Studio](https://aistudio.google.com/apikey)에서 무료로 발급받을 수 있습니다.

### 플랫폼별 추가 요구사항

- **macOS**: Xcode Command Line Tools
  ```bash
  xcode-select --install
  ```
- **Linux**: 시스템 의존성 설치 필요 ([Tauri Linux 가이드](https://tauri.app/start/prerequisites/#linux) 참고)
- **Windows**: [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) 및 WebView2

## 설치 및 실행

### 1. 저장소 클론

```bash
git clone https://github.com/<your-username>/seo-program.git
cd seo-program
```

### 2. 개발 모드 실행

```bash
cargo tauri dev
```

### 3. 프로덕션 빌드

```bash
cargo tauri build
```

또는 macOS용 빌드 스크립트 사용:

```bash
chmod +x build.sh
./build.sh
```

빌드 결과물은 `src-tauri/target/release/bundle/` 경로에 생성됩니다.

## 사용 방법

### 1. API 키 설정

앱 실행 후 좌측 사이드바에서 **설정** 메뉴로 이동하여 Google Gemini API 키를 입력합니다.

### 2. 콘텐츠 생성

1. **키워드** 입력 (예: "디지털 마케팅 전략")
2. **홍보할 서비스/제품** 정보 입력 (서비스명, 특징, URL 등)
3. 필요 시 **추가 지시사항** 입력
4. 선택적으로 **이미지 삽입 위치 추천** 토글 활성화
5. **콘텐츠 생성** 버튼 클릭

생성 과정은 4단계로 진행됩니다:
1. 경쟁 페이지 검색 (네이버 블로그)
2. 상위 페이지 내용 수집
3. 경쟁 분석 (Gemini AI)
4. SEO 콘텐츠 생성 (Gemini AI)

### 3. 콘텐츠 관리

- **생성 이력** 메뉴에서 이전에 생성한 콘텐츠를 확인하고 복사/삭제할 수 있습니다.
- 각 콘텐츠에 **피드백**(좋아요/별로에요 + 의견)을 남기면 이후 같은 키워드로 생성할 때 반영됩니다.

## 프로젝트 구조

```
seo-program/
├── src/                    # 프론트엔드
│   ├── index.html          # 메인 UI
│   ├── main.js             # UI 로직
│   └── style.css           # 스타일
├── src-tauri/              # 백엔드 (Rust)
│   ├── src/
│   │   ├── lib.rs          # Tauri 커맨드 및 앱 설정
│   │   ├── main.rs         # 엔트리포인트
│   │   ├── gemini.rs       # Gemini API 연동 (스트리밍)
│   │   ├── search.rs       # 네이버 검색 및 페이지 크롤링
│   │   ├── models.rs       # 데이터 모델 정의
│   │   └── db.rs           # SQLite 데이터베이스
│   ├── Cargo.toml          # Rust 의존성
│   └── tauri.conf.json     # Tauri 설정
├── build.sh                # macOS 빌드 스크립트
└── .gitignore
```

## 지원 모델

| 모델 | 설명 |
|------|------|
| `gemini-2.5-flash` | 빠르고 경제적 (기본값, 추천) |
| `gemini-2.5-flash-lite` | 가장 빠름, 최저 비용 |
| `gemini-2.5-pro` | 최고 품질, 느림 |

## 라이선스

MIT License
