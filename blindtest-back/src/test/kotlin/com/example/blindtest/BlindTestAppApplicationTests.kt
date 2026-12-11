package com.example.blindtest

import org.junit.jupiter.api.Test
import org.springframework.boot.test.context.SpringBootTest

@SpringBootTest(properties = ["blindtest.host-password=test"])
class BlindTestAppApplicationTests {

	@Test
	fun contextLoads() {
	}

}
