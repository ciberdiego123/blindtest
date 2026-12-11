# One image with everything: the Next.js site is built to static files and
# served by the Spring Boot backend, so the whole game is a single web service.

# 1. Build the frontend to plain HTML/JS (out/)
FROM node:22-alpine AS front
WORKDIR /front
COPY blindtest-front/package.json blindtest-front/package-lock.json ./
RUN npm ci
COPY blindtest-front/ ./
RUN npm run build

# 2. Build the backend jar with the frontend inside it
FROM eclipse-temurin:17-jdk AS back
WORKDIR /back
COPY blindtest-back/ ./
COPY --from=front /front/out ./src/main/resources/static
RUN chmod +x gradlew && ./gradlew bootJar --no-daemon -x test

# 3. Small runtime image
FROM eclipse-temurin:17-jre
WORKDIR /app
COPY --from=back /back/build/libs/*-SNAPSHOT.jar app.jar
# Free hosting plans have little memory
ENV JAVA_TOOL_OPTIONS="-XX:MaxRAMPercentage=75 -XX:+UseSerialGC"
EXPOSE 7070
CMD ["java", "-jar", "app.jar"]
