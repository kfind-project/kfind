const componentObjectKey = 'morphology-component-compact.kfc';

export const onRequestGet: PagesFunction<CloudflareBindings> = async (
  context,
) => {
  const accepted =
    context.request.cf?.clientAcceptEncoding ??
    context.request.headers.get('Accept-Encoding') ??
    '';
  const brotli = accepted.split(',').some((entry) => {
    const match =
      /^br(?:\s*;\s*q=(?<weight>1(?:\.0{0,3})?|0(?:\.\d{0,3})?))?$/iu.exec(
        entry.trim(),
      );
    return match !== null && Number(match.groups?.weight ?? 1) > 0;
  });
  const key = brotli ? `${componentObjectKey}.br` : componentObjectKey;
  const object = await context.env.KFIND_ASSETS.get(key);

  if (object === null) {
    return Response.json(
      { error: 'component resource is not available' },
      { status: 404 },
    );
  }

  const headers = new Headers();
  object.writeHttpMetadata(headers);
  headers.set('Content-Type', 'application/octet-stream');
  headers.set('Content-Length', object.size.toString());
  headers.set('ETag', object.httpEtag);
  headers.set('Vary', 'Accept-Encoding');
  headers.set('X-Content-Type-Options', 'nosniff');

  return new Response(object.body, { headers, encodeBody: 'manual' });
};
