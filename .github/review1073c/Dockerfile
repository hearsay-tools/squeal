FROM ubuntu:24.04 AS os
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends openssh-server openssh-client git python3 curl ca-certificates xz-utils procps rsync libatomic1 >/dev/null
RUN curl -fsSL https://nodejs.org/dist/v26.13.0/node-v26.13.0-linux-x64.tar.xz | tar -xJ -C /usr/local --strip-components=1 && node --version
# Fixture installs, made once and side by side: package-lock.json and node_modules.
FROM os AS v4
RUN mkdir -p /fx/4.1.10 && cd /fx/4.1.10 && printf '{"name":"fx","private":true,"type":"module","devDependencies":{"vitest":"4.1.10"}}\n' > package.json && npm install --ignore-scripts --no-audit --no-fund --silent && node_modules/.bin/vitest --version
FROM os AS v5
RUN mkdir -p /fx/5.0.3 && cd /fx/5.0.3 && printf '{"name":"fx","private":true,"type":"module","devDependencies":{"vitest":"5.0.3"}}\n' > package.json && npm install --ignore-scripts --no-audit --no-fund --silent && node_modules/.bin/vitest --version
FROM os AS jest
RUN mkdir -p /fx/jest && cd /fx/jest && printf '{"name":"fx","private":true,"devDependencies":{"jest":"30.2.0"}}\n' > package.json && npm install --ignore-scripts --no-audit --no-fund --silent && node_modules/.bin/jest --version
FROM os AS stable
COPY stable-package.json /opt/stable/package.json
RUN cd /opt/stable && npm install --silent --no-audit --no-fund --ignore-scripts
FROM os
RUN useradd -m -s /bin/bash host && useradd -m -s /bin/bash guest && usermod -p '*' guest && mkdir -p /run/sshd && chmod 0755 /home/host /home/guest
COPY --from=v4 --chown=host:host /fx/4.1.10 /fx/4.1.10
COPY --from=v5 --chown=host:host /fx/5.0.3 /fx/5.0.3
COPY --from=jest --chown=host:host /fx/jest /fx/jest
COPY --from=stable /opt/stable /opt/stable
