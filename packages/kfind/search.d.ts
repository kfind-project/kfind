import type {
  Match,
  ScopedSearchResult,
  SearchMatcher,
  SearchOptions,
  SearchQueryOptions,
  SourceOptions,
  SearchProgress,
} from "./generated/kfind.js";

export type {
  CandidatePlan,
  Match,
  MatchAtom,
  MatchOrigin,
  MorphologyLocation,
  MorphologyCoordinates,
  FollowingPredicate,
  MatchPrecision,
  MatchRecovery,
  PrecisionAlternative,
  ScopedSearchResult,
  SearchMatcher,
  SearchOptions,
  SearchProgress,
  SearchSession,
  SearchQueryOptions,
  SourceOptions,
  Span,
} from "./generated/kfind.js";

export interface MatchOccurrence {
  readonly primaryIndex: number;
  readonly alternativeIndices: readonly number[];
}

export interface OccurrenceOptions extends Omit<
  SourceOptions,
  "limit" | "details"
> {
  maxPendingMatches: number;
  occurrenceLimit?: number;
}
export interface Occurrence {
  primary: Match;
  alternatives: readonly Match[];
}
export declare function visitOccurrences(
  matcher: SearchMatcher,
  text: string,
  emit: (value: Occurrence) => boolean | void,
  options: OccurrenceOptions,
): SearchProgress;

export declare function matchOccurrences(
  matches: readonly Match[],
): MatchOccurrence[];

export interface SearchEngine {
  compile(query: string, options?: SearchQueryOptions): Promise<SearchMatcher>;
  search(
    text: string,
    query: string,
    options?: SearchOptions,
  ): Promise<ScopedSearchResult>;
  free(): void;
}

export type DocumentLocation =
  | {
      kind: "pdf";
      page: number;
      bounds: readonly [number, number, number, number];
    }
  | {
      kind: "xml";
      part: string;
      story: "body" | "header" | "footer" | "footnote" | "endnote";
      paragraph: number;
      cells: readonly { table: number; row: number; column: number }[];
    };
export interface ExtractedDocument {
  id: string;
  format: "pdf" | "docx" | "hwpx";
  pagesWithoutText: readonly number[];
  regions: readonly { text: string; location: DocumentLocation }[];
}
export interface DocumentSearchEngine extends SearchEngine {
  visitDocument(
    document: ExtractedDocument,
    matcher: SearchMatcher,
    emit: (hit: {
      id: string;
      region: number;
      location: DocumentLocation;
      match: Match;
    }) => boolean | void,
  ): { progress: SearchProgress[]; complete: boolean };
}
type ResourceProfile = "minimal" | "standard" | "full";
export declare function createKfind(options?: {
  resourceProfile?: ResourceProfile;
}): Promise<
  DocumentSearchEngine & {
    resourceStatus(): {
      profile: ResourceProfile | undefined;
      installed: string[];
    };
  }
>;

export interface MatchFlow {
  batchSize?: number;
  batchBytes?: number;
  signal?: AbortSignal;
}

export interface AsyncSearchMatcher {
  readonly transport?: "shared" | "message";
  visitMatchesAsync(
    text: string,
    emit: (match: Match) => boolean | void | Promise<boolean | void>,
    source?: SourceOptions,
    flow?: MatchFlow,
  ): Promise<{
    progress: SearchProgress;
    consumed: number;
    stopped: boolean;
    maxBatchSize: number;
    maxBatchBytes: number;
  }>;
  postgresPredicate(
    ...args: Parameters<SearchMatcher["postgresPredicate"]>
  ): Promise<ReturnType<SearchMatcher["postgresPredicate"]>>;
  free(): void;
}

export interface InputBatchFlow extends MatchFlow {
  inputCount: number;
  inputBytes: number;
}

export interface BatchSearchMatcher extends AsyncSearchMatcher {
  visitBatchAsync(
    texts: readonly string[],
    emit: (
      index: number,
      match: Match,
    ) => boolean | void | Promise<boolean | void>,
    source: SourceOptions | undefined,
    flow: InputBatchFlow,
  ): Promise<{
    progress: SearchProgress[];
    consumed: number;
    stopped: boolean;
    maxBatchSize: number;
    maxBatchBytes: number;
  }>;
}

export declare function createAsyncKfind(limits: {
  transport?: "auto" | "shared" | "message";
  workers: number;
  maxPendingRequests: number;
  maxPendingBytes: number;
}): Promise<{
  readonly transport: "shared" | "message";
  compile: typeof compileAsync;
  withMatcher<T>(
    query: string,
    options: SearchQueryOptions | undefined,
    use: (matcher: Awaited<ReturnType<typeof compileAsync>>) => T | Promise<T>,
    signal?: AbortSignal,
  ): Promise<T>;
  free(): Promise<void>;
}>;

export interface StreamSearchMatcher extends BatchSearchMatcher {
  visitByteStreamAsync(
    chunks: AsyncIterable<Uint8Array>,
    emit: (match: Match) => boolean | void | Promise<boolean | void>,
    source: SourceOptions | undefined,
    flow: MatchFlow & {
      workspaceBytes: number;
      replayBytes?: number;
      encoding?:
        | "auto"
        | "utf-8"
        | "utf-16le"
        | "utf-16be"
        | "cp949"
        | "euc-kr"
        | "windows-949";
    },
  ): ReturnType<StreamSearchMatcher["visitStreamAsync"]>;
  visitStreamAsync(
    chunks: AsyncIterable<string>,
    emit: (match: Match) => boolean | void | Promise<boolean | void>,
    source: SourceOptions | undefined,
    flow: MatchFlow & { workspaceBytes: number; replayBytes?: number },
  ): Promise<
    Awaited<ReturnType<AsyncSearchMatcher["visitMatchesAsync"]>> & {
      inputExhausted: boolean;
    }
  >;
  visitOccurrencesAsync(
    text: string,
    emit: (value: Occurrence) => boolean | void | Promise<boolean | void>,
    options: OccurrenceOptions,
    flow?: MatchFlow,
  ): ReturnType<AsyncSearchMatcher["visitMatchesAsync"]>;
}

export declare function compileAsync(
  query: string,
  options?: SearchQueryOptions,
  signal?: AbortSignal,
  transport?: "auto" | "shared" | "message",
): Promise<StreamSearchMatcher & DatabaseMatcher>;

export interface DatabaseMatcher extends AsyncSearchMatcher {
  mysqlPredicate(
    ...args: Parameters<SearchMatcher["mysqlPredicate"]>
  ): Promise<ReturnType<SearchMatcher["mysqlPredicate"]>>;
  mongoFilter(
    ...args: Parameters<SearchMatcher["mongoFilter"]>
  ): Promise<ReturnType<SearchMatcher["mongoFilter"]>>;
}

type DatabaseProgress = {
  documents: number;
  consumed: number;
  exhausted: boolean;
  verification: ReadonlySet<SearchProgress["verification"]>;
  presentationLimited: boolean;
  reason: "consumer-stop" | "match-limit" | "document-limit" | "exhausted";
};
interface CandidateAdapter {
  readonly candidates: {
    original: "all" | "empty" | "restricted";
    effective: "all" | "empty" | "restricted";
    anchorBytes?: number;
    nodes: number;
    bindings: number;
  };
  withPolicy<K>(policy: {
    allowFullScan?: boolean;
    maxCandidateDocuments?: number;
    maxCandidateBytes?: number;
    timeoutMs?: number;
  }): <Row extends object>(
    rows: AsyncIterable<Row> | Iterable<Row>,
    limit: number,
    key: (row: Row) => K,
    emit: (row: Row, name: string, hit: Match) => boolean | void,
    signal?: AbortSignal,
  ) => Promise<{
    documents: number;
    candidates: number;
    bytes: number;
    lastVerified: K | undefined;
    verification: ReadonlySet<SearchProgress["verification"]>;
    presentationLimited: boolean;
    exhausted: boolean;
    reason:
      | "exhausted"
      | "document-limit"
      | "candidate-documents"
      | "candidate-bytes"
      | "timeout"
      | "consumer-stop";
  }>;
}

type DatabaseRows = CandidateAdapter &
  Pick<ReturnType<typeof postgresSearch>, "page"> & {
    visitMatches<Row extends object>(
      rows: AsyncIterable<Row> | Iterable<Row>,
      limit: number,
      emit: (row: Row, name: string, hit: Match) => boolean | void,
      signal?: AbortSignal,
      matchLimit?: number,
    ): Promise<
      DatabaseProgress & { enumeration: SearchProgress["enumeration"] }
    >;
  };
type AsyncDatabaseRows<M> = CandidateAdapter & {
  visitMatchesAsync<Row extends object>(
    rows: AsyncIterable<Row> | Iterable<Row>,
    limit: number,
    emit: (
      row: Row,
      name: string,
      hit: Match,
    ) => boolean | void | Promise<boolean | void>,
    flow?: M extends BatchSearchMatcher
      ? MatchFlow | InputBatchFlow
      : MatchFlow,
    matchLimit?: number,
  ): Promise<
    DatabaseProgress & {
      enumerations: ReadonlySet<SearchProgress["enumeration"]>;
    }
  >;
};
type MysqlCondition = ReturnType<SearchMatcher["mysqlPredicate"]>;
type MongoCondition = ReturnType<SearchMatcher["mongoFilter"]>;
type DatabaseOptions = Omit<SourceOptions, "limit" | "details">;
export declare function mysqlSearch(
  ...args: Parameters<typeof postgresSearch>
): MysqlCondition & DatabaseRows;
export declare function mysqlSearchAsync<M extends DatabaseMatcher>(
  matcher: M,
  fields: readonly string[],
  bound?: number,
  options?: DatabaseOptions,
): Promise<MysqlCondition & AsyncDatabaseRows<M>>;
export declare function mongoSearch(
  matcher: SearchMatcher,
  fields: readonly string[],
  options?: DatabaseOptions,
): MongoCondition & DatabaseRows;
export declare function mongoSearchAsync<M extends DatabaseMatcher>(
  matcher: M,
  fields: readonly string[],
  options?: DatabaseOptions,
): Promise<MongoCondition & AsyncDatabaseRows<M>>;

export declare function postgresSearchAsync<M extends AsyncSearchMatcher>(
  matcher: M,
  fields: readonly string[],
  bound?: number,
  options?: Omit<SourceOptions, "limit" | "details">,
): Promise<
  ReturnType<SearchMatcher["postgresPredicate"]> &
    CandidateAdapter & {
      visitMatchesAsync<Row extends object>(
        rows: AsyncIterable<Row> | Iterable<Row>,
        limit: number,
        emit: (
          row: Row,
          name: string,
          hit: Match,
        ) => boolean | void | Promise<boolean | void>,
        flow?: M extends BatchSearchMatcher
          ? MatchFlow | InputBatchFlow
          : MatchFlow,
      ): Promise<{
        documents: number;
        consumed: number;
        exhausted: boolean;
        reason: "consumer-stop" | "document-limit" | "exhausted";
        enumerations: ReadonlySet<SearchProgress["enumeration"]>;
        verification: ReadonlySet<SearchProgress["verification"]>;
        presentationLimited: boolean;
      }>;
    }
>;

export declare function postgresSearch(
  matcher: SearchMatcher,
  fields: readonly string[],
  bound?: number,
  options?: Omit<SourceOptions, "limit" | "details">,
): ReturnType<SearchMatcher["postgresPredicate"]> &
  CandidateAdapter & {
    visitMatches<Row extends object>(
      rows: AsyncIterable<Row> | Iterable<Row>,
      limit: number,
      emit: (row: Row, name: string, hit: Match) => boolean | void,
      signal?: AbortSignal,
    ): Promise<{
      documents: number;
      exhausted: boolean;
      verification: ReadonlySet<SearchProgress["verification"]>;
      presentationLimited: boolean;
      enumeration: SearchProgress["enumeration"];
    }>;
    page<Row extends object>(
      rows: AsyncIterable<Row> | Iterable<Row>,
      limit: number,
      visit: (
        row: Row,
        hits: readonly { name: string; result: ScopedSearchResult }[],
      ) => void | Promise<void>,
      signal?: AbortSignal,
    ): Promise<{
      documents: number;
      exhausted: boolean;
      verification: ReadonlySet<SearchProgress["verification"]>;
      presentationLimited: boolean;
    }>;
  };
