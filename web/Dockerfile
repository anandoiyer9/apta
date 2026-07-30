FROM node:22-bookworm-slim AS build
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY . .
ARG NEXT_PUBLIC_RINA_API_BASE=http://127.0.0.1:8080
ENV NEXT_PUBLIC_RINA_API_BASE=$NEXT_PUBLIC_RINA_API_BASE
RUN npm run build

FROM node:22-bookworm-slim
WORKDIR /app
COPY --from=build /app ./
ENV NODE_ENV=production
EXPOSE 3000
CMD ["npm", "run", "start", "--", "--host", "0.0.0.0"]
